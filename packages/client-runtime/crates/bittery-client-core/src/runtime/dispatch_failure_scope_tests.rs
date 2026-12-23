use super::*;

#[test]
fn expired_dispatch_lease_drop_cannot_release_its_successor() {
    let leases = Arc::new(DispatchLeases::default());
    let old = leases.acquire("operation", 0).unwrap();
    let successor = leases.acquire("operation", DISPATCH_LEASE_MS).unwrap();
    drop(old);
    assert!(
        leases.acquire("operation", DISPATCH_LEASE_MS).is_none(),
        "old lease removed the successor's registered owner"
    );
    drop(successor);
    assert!(leases.acquire("operation", DISPATCH_LEASE_MS).is_some());
}

#[test]
fn expired_dispatch_lease_defer_cannot_change_its_successor() {
    let leases = Arc::new(DispatchLeases::default());
    let old = leases.acquire("operation", 0).unwrap();
    let successor = leases.acquire("operation", DISPATCH_LEASE_MS).unwrap();
    let deadline = leases.deadline("operation").unwrap();
    assert!(!old.defer_until(u64::MAX));
    assert_eq!(leases.deadline("operation"), Some(deadline));
    assert!(leases.acquire("operation", DISPATCH_LEASE_MS).is_none());
    drop(successor);
    assert!(leases.acquire("operation", DISPATCH_LEASE_MS).is_some());
}

#[test]
fn saturated_dispatch_deadlines_still_keep_distinct_registrations() {
    let leases = Arc::new(DispatchLeases::default());
    let old = leases.acquire("operation", u64::MAX - 1).unwrap();
    let successor = leases.acquire("operation", u64::MAX).unwrap();
    assert!(!old.defer_until(1));
    assert_eq!(leases.deadline("operation"), Some(u64::MAX));
    drop(successor);
    assert_eq!(leases.deadline("operation"), None);
}
