use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

fn delayed(ms: u64, v: Option<&'static str>) -> ProviderFuture<'static, &'static str> {
    Box::pin(async move {
        tokio::time::sleep(Duration::from_millis(ms)).await;
        v
    })
}

#[tokio::test]
async fn does_not_wait_for_slow_lower_priority_provider() {
    let t = Instant::now();
    let r = first_by_priority(
        vec![delayed(10, Some("genius")), delayed(1500, Some("ovh"))],
        |_| true,
    )
    .await;
    assert_eq!(r, Some("genius"));
    assert!(t.elapsed() < Duration::from_millis(1000));
}

#[tokio::test]
async fn respects_priority_even_if_lower_finishes_first() {
    let r = first_by_priority(
        vec![delayed(80, Some("genius")), delayed(5, Some("ovh"))],
        |_| true,
    )
    .await;
    assert_eq!(r, Some("genius"));
}

#[tokio::test]
async fn falls_through_none_and_returns_none_when_all_empty() {
    let r = first_by_priority(vec![delayed(5, None), delayed(10, Some("b"))], |_| true).await;
    assert_eq!(r, Some("b"));
    let r = first_by_priority(vec![delayed(5, None), delayed(10, None)], |_| true).await;
    assert_eq!(r, None);
}

#[tokio::test]
async fn falls_back_to_first_non_good_when_none_is_good() {
    let r = first_by_priority(
        vec![delayed(5, Some("plain1")), delayed(10, Some("plain2"))],
        |v| v.starts_with("synced"),
    )
    .await;
    assert_eq!(r, Some("plain1"));
    let r = first_by_priority(
        vec![delayed(5, Some("plain1")), delayed(10, Some("synced2"))],
        |v| v.starts_with("synced"),
    )
    .await;
    assert_eq!(r, Some("synced2"));
}

#[tokio::test]
async fn retries_only_on_timeout() {
    let calls = AtomicUsize::new(0);
    let r: Option<u8> = retry_on_timeout("t", 2, Duration::from_millis(30), || {
        let n = calls.fetch_add(1, Ordering::SeqCst);
        async move {
            if n == 0 {
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            Some(7)
        }
    })
    .await;
    assert_eq!(r, Some(7));
    assert_eq!(calls.load(Ordering::SeqCst), 2);

    let calls2 = AtomicUsize::new(0);
    let r: Option<u8> = retry_on_timeout("t", 2, Duration::from_millis(30), || {
        calls2.fetch_add(1, Ordering::SeqCst);
        async { None }
    })
    .await;
    assert_eq!(r, None);
    assert_eq!(calls2.load(Ordering::SeqCst), 1, "un None explícito no se reintenta");
}

#[tokio::test]
async fn gives_up_after_bounded_attempts() {
    let calls = AtomicUsize::new(0);
    let r: Option<u8> = retry_on_timeout("t", 2, Duration::from_millis(20), || {
        calls.fetch_add(1, Ordering::SeqCst);
        async {
            tokio::time::sleep(Duration::from_millis(500)).await;
            Some(1)
        }
    })
    .await;
    assert_eq!(r, None);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}
