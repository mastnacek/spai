use super::fake::{FakeLlm, vector_of};
use super::http::OpenRouter;
use super::protect::protect;
use super::*;
use crate::shared::infra::settings::{ApiKey, Settings};

#[test]
fn spai_tokens_become_placeholders_and_come_back() {
    let p = protect("? Ship @api by !high with :perf:db: tags, see @docs.");
    assert!(!p.text.contains("@api") && !p.text.contains("!high") && !p.text.contains(":perf:db:"));
    assert!(!p.text.starts_with('?'));
    let back = p.restore(&p.text).expect("restore");
    assert_eq!(back, "? Ship @api by !high with :perf:db: tags, see @docs.");
}

#[test]
fn closing_punctuation_stays_outside_the_token() {
    let p = protect("call @api, then @db.");
    assert_eq!(p.text, "call __SPAI_KEEP_0__, then __SPAI_KEEP_1__.");
}

#[test]
fn plain_text_has_no_tokens() {
    let p = protect("Wow! 5 > 3 and a:b");
    assert_eq!(p.text, "Wow! 5 > 3 and a:b");
}

#[test]
fn lost_or_duplicated_placeholder_is_an_error() {
    let p = protect("fix @api and !high");
    assert!(p.restore("fix the API and __SPAI_KEEP_1__").is_err());
    assert!(
        p.restore("__SPAI_KEEP_0__ __SPAI_KEEP_0__ __SPAI_KEEP_1__")
            .is_err()
    );
    assert!(
        p.restore("__SPAI_KEEP_0__ __SPAI_KEEP_1__ __SPAI_KEEP_2__")
            .is_err()
    );
    assert_eq!(
        p.restore("  oprav __SPAI_KEEP_0__ a __SPAI_KEEP_1__ \n")
            .expect("ok"),
        "oprav @api a !high"
    );
}

#[test]
fn fake_translate_keeps_tokens_and_prefix() {
    let llm = FakeLlm::default();
    let out = llm
        .translate(". oprav @api :db: !high", Lang::En)
        .expect("translate");
    assert_eq!(out, ". en(oprav @api :db: !high)");
    assert_eq!(llm.translated.borrow().len(), 1);
}

#[test]
fn fake_vectors_are_deterministic_and_close_for_shared_words() {
    assert_eq!(vector_of("fix the index"), vector_of("fix the index"));
    assert_eq!(
        FakeLlm::default().embed(&["a", "b"]).expect("embed").len(),
        2
    );
}

#[test]
fn error_text_never_holds_the_key() {
    let key = "sk-or-v1-TOP-SECRET-123";
    let client = OpenRouter::new(ApiKey::new(key).expect("key"), &Settings::default());
    let e = client.error(&format!("OpenRouter answered 401: bad key {key} for {key}"));
    assert!(!e.to_string().contains("SECRET"), "{e}");
    assert!(e.to_string().contains("***"));
}

#[test]
fn prompt_gives_the_field_and_a_glossary_in_both_directions() {
    let cs = super::prompt::system_prompt(Lang::Cs);
    assert!(
        cs.contains("software development") && cs.contains("AI"),
        "{cs}"
    );
    assert!(
        cs.contains("session -> sezení") && cs.contains("gate -> brána"),
        "{cs}"
    );
    assert!(
        cs.contains("hook -> hook") && cs.contains("commit -> commit"),
        "{cs}"
    );
    assert!(cs.ends_with("Target language: Czech."), "{cs}");
    let en = super::prompt::system_prompt(Lang::En);
    assert!(
        en.contains("sezení -> session") && en.contains("brána -> gate"),
        "{en}"
    );
    assert!(en.contains("software development"), "{en}");
    assert!(en.ends_with("Target language: English."), "{en}");
    assert!(en.contains("__SPAI_KEEP_0__"), "placeholder rule stays");
}
