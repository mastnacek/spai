use super::*;
use crate::shared::entries::testkit::{OLD, OLD_FILE, project};
use crate::shared::infra::openrouter::fake::FakeLlm;
use crate::shared::infra::store::testdir::TestDir;

fn database(t: &TestDir) -> Db {
    Db::open(&t.path().join("central/index.db")).expect("open")
}

#[test]
fn without_a_copy_the_json_has_a_null_body_cs_and_the_english_body() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    let db = database(&t);
    for db in [None, Some(&db)] {
        let r = run(&p, "1", db).expect("show");
        assert!(r.body_cs.is_none() && !r.body_cs_stale && r.fresh_body_cs().is_none());
        let v = serde_json::to_value(&r).expect("json");
        assert!(v["body_cs"].is_null(), "{v}");
        assert_eq!(v["body_cs_stale"], false);
        assert!(v["body"].as_str().is_some_and(|b| b.contains("- [x] one")));
    }
}

#[test]
fn with_a_copy_the_json_has_both_bodies_and_the_english_one_is_unchanged() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    let db = database(&t);
    let stored = Backlog::at(&p.spai_dir).find("1").expect("find");
    czech_body::refresh(&db, &FakeLlm::default(), &root_key(&p.root), &stored, false)
        .expect("refresh");
    let r = run(&p, "1", Some(&db)).expect("show");
    let v = serde_json::to_value(&r).expect("json");
    assert_eq!(v["body"], stored.record.body.as_str());
    let cs = v["body_cs"].as_str().expect("body_cs");
    assert!(
        cs.contains("- [x] cs(one)") && cs.contains("- [ ] cs(two)"),
        "{cs}"
    );
    assert_eq!(v["body_cs_stale"], false);
    assert_eq!(r.fresh_body_cs(), Some(cs));
}

#[test]
fn an_old_copy_is_marked_stale_and_not_fresh() {
    let t = TestDir::new();
    let p = project(&t, "alpha", &[(OLD_FILE, OLD)]);
    let db = database(&t);
    let stored = Backlog::at(&p.spai_dir).find("1").expect("find");
    czech_body::refresh(&db, &FakeLlm::default(), &root_key(&p.root), &stored, false)
        .expect("refresh");
    Backlog::at(&p.spai_dir)
        .update("1", "2026-11-20 10:00:00", |r| {
            r.body = r.body.replace("- [ ] two", "- [ ] three");
            Ok(())
        })
        .expect("edit");
    let r = run(&p, "1", Some(&db)).expect("show");
    assert!(r.body_cs.is_some() && r.body_cs_stale && r.fresh_body_cs().is_none());
}
