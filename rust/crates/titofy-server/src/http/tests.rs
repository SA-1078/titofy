use std::collections::HashMap;

use super::prune::{prune_finished, MAX_FINISHED_ENTRIES};
use super::router::bind_addr;
use super::tasks::task_progress;

#[test]
fn bind_addr_wraps_ipv6_in_brackets() {
    assert_eq!(bind_addr("127.0.0.1", 8642), "127.0.0.1:8642");
    assert_eq!(bind_addr("localhost", 8642), "localhost:8642");
    assert_eq!(bind_addr("::1", 8642), "[::1]:8642");
    assert_eq!(bind_addr("[::1]", 8642), "[::1]:8642");
}

#[test]
fn task_progress_is_clamped() {
    assert_eq!(task_progress(-50), 10);
    assert_eq!(task_progress(0), 10);
    assert_eq!(task_progress(100), 98);
    assert_eq!(task_progress(5000), 98);
}

#[test]
fn prune_keeps_active_and_newest_finished() {
    let mut map: HashMap<String, &str> = HashMap::new();
    map.insert("tr-000001".into(), "running"); // activa y la más antigua
    for n in 2..=12 {
        map.insert(format!("tr-{n:06}"), "done");
    }
    prune_finished(&mut map, 3, |s| *s == "running");
    assert!(map.contains_key("tr-000001"), "las activas nunca se purgan");
    assert_eq!(map.len(), 4);
    for n in 10..=12 {
        assert!(map.contains_key(&format!("tr-{n:06}")));
    }
    assert!(MAX_FINISHED_ENTRIES > 0);
}
