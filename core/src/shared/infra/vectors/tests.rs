use super::*;

#[test]
fn cosine_of_known_vectors() {
    assert!((cosine(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
    assert!(cosine(&[1.0, 0.0], &[0.0, 1.0]).abs() < 1e-6);
    assert!((cosine(&[1.0, 0.0], &[-1.0, 0.0]) + 1.0).abs() < 1e-6);
    assert_eq!(cosine(&[1.0], &[1.0, 2.0]), 0.0);
    assert_eq!(cosine(&[0.0, 0.0], &[1.0, 2.0]), 0.0);
}

#[test]
fn vector_text_and_hash() {
    let tags = vec!["a".to_string(), "b".to_string()];
    assert_eq!(vector_text("Todo", "Fix it", &tags), "Todo: Fix it [a b]");
    assert_eq!(vector_text("Note", "x", &[]), "Note: x []");
    assert_eq!(text_hash("a"), text_hash("a"));
    assert_ne!(text_hash("a"), text_hash("b"));
    assert_eq!(text_hash("").len(), 16);
}
