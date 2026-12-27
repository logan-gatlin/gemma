use rtrb::{Consumer, Producer, RingBuffer};

pub fn ring<T: Default>(length: usize) -> (Producer<T>, Consumer<T>) {
    let (mut tx, mut rx) = RingBuffer::new(length);
    while tx.push(T::default()).is_ok() {}
    while rx.pop().is_ok() {}
    (tx, rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_ring_is_empty_and_takes_as_much_as_it_should() {
        let (mut tx, mut rx) = ring::<u32>(100);
        assert!(rx.pop().is_err());
        assert!((0..100).all(|n| tx.push(n).is_ok()) && tx.push(100).is_err());
        assert!((0..100).all(|n| rx.pop() == Ok(n)));
    }
}
