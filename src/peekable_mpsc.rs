use tokio::sync::mpsc;

pub fn channel<T>(buffer: usize) -> (mpsc::Sender<T>, PeekableReceiver<T>) {
    let (tx, rx) = mpsc::channel(buffer);
    (tx, PeekableReceiver::new(rx))
}

pub struct PeekableReceiver<T> {
    rx: mpsc::Receiver<T>,
    head: Option<T>,
}

impl<T> PeekableReceiver<T> {
    pub fn new(rx: mpsc::Receiver<T>) -> Self {
        Self { rx, head: None }
    }

    /// Waits for an element and returns a reference to the oldest one without removing it.
    /// Returns `None` once the sender is dropped and the queue is drained.
    pub async fn peek(&mut self) -> Option<&T> {
        if self.head.is_none() {
            self.head = self.rx.recv().await;
        }
        self.head.as_ref()
    }

    /// Non-blocking variant.
    pub fn try_peek(&mut self) -> Option<&T> {
        if self.head.is_none() {
            self.head = self.rx.try_recv().ok();
        }
        self.head.as_ref()
    }

    /// Mutable access to the head, if you need to update it in place.
    pub async fn peek_mut(&mut self) -> Option<&mut T> {
        if self.head.is_none() {
            self.head = self.rx.recv().await;
        }
        self.head.as_mut()
    }

    /// Explicitly removes the head (waits if the queue is empty).
    pub async fn pop(&mut self) -> Option<T> {
        match self.head.take() {
            Some(v) => Some(v),
            None => self.rx.recv().await,
        }
    }

    pub async fn push_back(&mut self, item: T) {
        if self.head.is_some() {
            panic!(
                "elements can only be pushed back into the queue after popping, not after peeking"
            );
        }
        self.head = Some(item);
    }

    /// Drains all remaining elements from the channel into a Vec. Note that this explicitly closes the channel, if it is still open.
    pub async fn drain(mut self) -> Vec<T> {
        let mut items = Vec::new();
        self.rx.close();
        while let Some(item) = self.pop().await {
            items.push(item);
        }
        items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn peek_before_send_is_none() {
        let (_tx, mut rx) = channel::<u64>(10);
        assert_eq!(rx.try_peek(), None);
    }

    #[tokio::test]
    async fn pop_before_send_blocks() {
        let (_tx, mut rx) = channel::<u64>(10);
        let _ = tokio::time::timeout(std::time::Duration::from_millis(100), rx.pop())
            .await
            .unwrap_err();
    }

    #[tokio::test]
    async fn peek_retains_queue_head() {
        let (tx, mut rx) = channel(10);

        assert_eq!(rx.try_peek(), None);
        tx.send(1).await.unwrap();
        assert_eq!(rx.peek().await, Some(&1));
        assert_eq!(rx.try_peek(), Some(&1));
        assert_eq!(rx.peek().await, Some(&1));
        assert_eq!(rx.try_peek(), Some(&1));
        assert_eq!(rx.pop().await, Some(1));
    }

    #[tokio::test]
    async fn pop_removes_queue_head() {
        let (tx, mut rx) = channel(10);

        assert_eq!(rx.try_peek(), None);
        tx.send(1).await.unwrap();
        assert_eq!(rx.peek().await, Some(&1));
        assert_eq!(rx.pop().await, Some(1));
        assert_eq!(rx.try_peek(), None);
    }

    #[tokio::test]
    async fn drain_returns_unpopped_elements() {
        let (tx, mut rx) = channel(10);

        tx.send(1).await.unwrap();
        tx.send(2).await.unwrap();
        tx.send(3).await.unwrap();
        tx.send(4).await.unwrap();
        tx.send(5).await.unwrap();

        assert_eq!(rx.pop().await, Some(1));
        assert_eq!(rx.pop().await, Some(2));

        let remaining = rx.drain().await;

        assert_eq!(remaining, vec![3, 4, 5]);
    }

    #[tokio::test]
    async fn drain_returns_empty_vec_if_all_elements_were_popped() {
        let (tx, mut rx) = channel(10);

        tx.send(1).await.unwrap();
        tx.send(2).await.unwrap();
        tx.send(3).await.unwrap();
        tx.send(4).await.unwrap();
        tx.send(5).await.unwrap();

        assert_eq!(rx.pop().await, Some(1));
        assert_eq!(rx.pop().await, Some(2));
        assert_eq!(rx.pop().await, Some(3));
        assert_eq!(rx.pop().await, Some(4));
        assert_eq!(rx.pop().await, Some(5));

        let remaining = rx.drain().await;

        assert_eq!(remaining, vec![]);
    }

    #[tokio::test]
    async fn drain_still_works_if_all_senders_were_dropped() {
        let (tx, mut rx) = channel(10);

        tx.send(1).await.unwrap();
        tx.send(2).await.unwrap();
        tx.send(3).await.unwrap();
        tx.send(4).await.unwrap();
        tx.send(5).await.unwrap();

        assert_eq!(rx.pop().await, Some(1));
        drop(tx);
        assert_eq!(rx.pop().await, Some(2));

        let remaining = rx.drain().await;

        assert_eq!(remaining, vec![3, 4, 5]);
    }

    #[tokio::test]
    async fn drain_still_works_if_receiver_was_closed_before() {
        let (tx, mut rx) = channel(10);

        tx.send(1).await.unwrap();
        tx.send(2).await.unwrap();
        tx.send(3).await.unwrap();
        tx.send(4).await.unwrap();
        tx.send(5).await.unwrap();

        assert_eq!(rx.pop().await, Some(1));
        rx.rx.close();
        assert_eq!(rx.pop().await, Some(2));

        let remaining = rx.drain().await;

        assert_eq!(remaining, vec![3, 4, 5]);
    }
}
