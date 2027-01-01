//! Guard the order in which the CI runner prepares models.
#[test]
fn download_all_profiles_before_selecting_ctranslate2() {
    let workflow = include_str!("../.github/workflows/checks.yml");
    let job = workflow.split_once("\n  weights:\n").unwrap().1.split_once("\n  weekly:").unwrap().0;
    let (profiles, ct2) = job.split_once("SPEECH_CT2_DIR:").unwrap();
    assert!(profiles.contains("for profile in compact bilingual vi-cpu"));
    assert!(profiles.contains("target/debug/xspeech models"));
    assert!(ct2.contains("bash scripts/fetch-test-ct2.sh"));
    assert!(ct2.contains("--features weights,accelerated --test weights"));
}
