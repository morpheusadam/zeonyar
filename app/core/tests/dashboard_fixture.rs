//! Dashboard parser against an answer shaped like the plugin output (numbers as strings).
use wpyar_core::dashboard::{Dashboard, Layout};

#[test]
fn plugin_shaped_answer_with_string_numbers() {
    let v: serde_json::Value = serde_json::from_str(
        r#"{"posts":{"published":7,"drafts":1,"scheduled":0},"pending_comments":2,"new_form_messages":0,
        "woocommerce":{"currency":"USD","sales":{"today":"10.50","yesterday":"0","week":"70","prev_week":"35","month":"300","prev_month":"300"},
        "daily":{"2026-12-16":"10.5"},"order_counts":{"processing":2,"completed":2},"low_stock":0,"out_of_stock":0}}"#,
    )
    .unwrap();
    let d = Dashboard::parse(&v);
    assert!((d.today - 10.5).abs() < 1e-9);
    assert_eq!(d.completed_percent(), 50);
    assert_eq!(d.attention(), 2);
    assert_eq!(Layout::default().visible().len(), 12);
}
