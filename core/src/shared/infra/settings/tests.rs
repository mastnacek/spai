use super::*;
use crate::shared::infra::store::testdir::TestDir;

fn write_file(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, text).expect("write");
}

#[test]
fn defaults_without_a_file() {
    let t = TestDir::new();
    let env = Env {
        home: Some(t.path().to_path_buf()),
        ..Env::default()
    };
    assert_eq!(load_settings(&env), Settings::default());
    assert_eq!(Settings::default().similarity_threshold, 85);
    assert_eq!(Settings::default().related_threshold, 80);
    assert!(load_api_key(&env).is_none());
}

#[test]
fn config_dir_wins_over_appdata_and_home() {
    let t = TestDir::new();
    let (cfg, app, home) = (
        t.path().join("cfg"),
        t.path().join("app"),
        t.path().join("home"),
    );
    write_file(
        &cfg.join(SETTINGS_FILE),
        r#"{"chat_model":"a/chat","similarity_threshold":70,"related_threshold":65}"#,
    );
    write_file(
        &app.join("herdr/plugins/config/pi.herdr-sidebar")
            .join(SETTINGS_FILE),
        r#"{"chat_model":"b/chat"}"#,
    );
    write_file(
        &home.join(".pi/agent").join(SETTINGS_FILE),
        r#"{"chat_model":"c/chat"}"#,
    );
    let env = Env {
        config_dir: Some(cfg),
        appdata: Some(app.clone()),
        home: Some(home.clone()),
        api_key: None,
        ..Env::default()
    };
    let s = load_settings(&env);
    assert_eq!(s.chat_model, "a/chat");
    assert_eq!(s.embedding_model, DEFAULT_EMBEDDING_MODEL);
    assert_eq!(s.similarity_threshold, 70);
    assert_eq!(s.related_threshold, 65);

    let env = Env {
        appdata: Some(app),
        home: Some(home),
        ..Env::default()
    };
    assert_eq!(load_settings(&env).chat_model, "b/chat");
}

#[test]
fn key_order_env_then_settings_then_auth_json() {
    let t = TestDir::new();
    let (cfg, home) = (t.path().join("cfg"), t.path().join("home"));
    write_file(
        &home.join(".pi/agent/auth.json"),
        r#"{"openrouter":{"type":"api_key","key":"from-auth"}}"#,
    );
    let mut env = Env {
        config_dir: Some(cfg.clone()),
        home: Some(home),
        ..Env::default()
    };
    assert_eq!(load_api_key(&env).expect("auth").expose(), "from-auth");

    write_file(&cfg.join(SETTINGS_FILE), r#"{"api_key":"from-settings"}"#);
    assert_eq!(
        load_api_key(&env).expect("settings").expose(),
        "from-settings"
    );

    env.api_key = Some("from-env".to_string());
    assert_eq!(load_api_key(&env).expect("env").expose(), "from-env");
}

#[test]
fn auth_json_accepts_access_and_api_key_fields() {
    let t = TestDir::new();
    let home = t.path().to_path_buf();
    let env = Env {
        home: Some(home.clone()),
        ..Env::default()
    };
    write_file(
        &home.join(".pi/agent/auth.json"),
        r#"{"openrouter":{"access":"tok-1"}}"#,
    );
    assert_eq!(load_api_key(&env).expect("access").expose(), "tok-1");
    write_file(
        &home.join(".pi/agent/auth.json"),
        r#"{"openrouter":{"apiKey":"tok-2"}}"#,
    );
    assert_eq!(load_api_key(&env).expect("apiKey").expose(), "tok-2");
    write_file(
        &home.join(".pi/agent/auth.json"),
        r#"{"other":{"key":"x"}}"#,
    );
    assert!(load_api_key(&env).is_none());
}

#[test]
fn key_is_not_visible_in_debug() {
    let key = ApiKey::new("sk-very-secret").expect("key");
    assert!(!format!("{key:?}").contains("secret"));
    assert!(ApiKey::new("   ").is_none());
}
