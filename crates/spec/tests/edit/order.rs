use super::{Order, Spot};

#[test]
fn places_are_given_in_the_written_text() {
    let mut order = Order::new(4);
    order.remove(0);
    order.remove(2);
    assert_eq!(order.insert(0), Some(Spot::Before(1)));
    assert_eq!(order.insert(1), Some(Spot::Before(1)));
    assert_eq!(order.insert(3), Some(Spot::After(1)));
    assert_eq!(order.insert(4), Some(Spot::After(1)));
    assert_eq!(order.insert(99), Some(Spot::After(3)));
}

#[test]
fn nothing_can_be_placed_beside_only_new_entries() {
    let mut order = Order::new(1);
    order.remove(0);
    assert_eq!(order.insert(0), None);
}
