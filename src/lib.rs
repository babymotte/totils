#[cfg(feature = "mpsc_multiplexer")]
#[doc(hidden)]
pub use paste;
use tokio::select;

#[cfg(feature = "mpsc_multiplexer")]
mod mpsc_multiplexer;
#[cfg(feature = "trace_collector")]
pub mod trace_collector;
#[cfg(feature = "while_select")]
pub mod while_select;

#[cfg(feature = "peekable_mpsc")]
pub mod peekable_mpsc;

pub trait CancelOn {
    type Output;
    fn or_cancel_on(self, cancel: impl Future) -> impl Future<Output = Option<Self::Output>>;
}

impl<F: Future> CancelOn for F {
    type Output = F::Output;

    async fn or_cancel_on(self, cancel: impl Future) -> Option<Self::Output> {
        select! {
            biased;
            _ = cancel => None,
            output = self => Some(output),
        }
    }
}

pub trait ReceiveOrCancelOn {
    type Output;
    fn recv_or_cancel_on(
        &mut self,
        cancel: impl Future,
    ) -> impl Future<Output = Option<Self::Output>>;
}

impl<T> ReceiveOrCancelOn for tokio::sync::mpsc::Receiver<T> {
    type Output = T;

    async fn recv_or_cancel_on(&mut self, cancel: impl Future) -> Option<Self::Output> {
        self.recv().or_cancel_on(cancel).await.flatten()
    }
}

impl<T> ReceiveOrCancelOn for tokio::sync::oneshot::Receiver<T> {
    type Output = T;

    async fn recv_or_cancel_on(&mut self, cancel: impl Future) -> Option<Self::Output> {
        self.or_cancel_on(cancel).await.untangle_ok()
    }
}

pub trait Untangle {
    type Output;
    fn untangle(self) -> Self::Output;
}

impl<T, E> Untangle for Option<Result<T, E>> {
    type Output = Result<Option<T>, E>;
    fn untangle(self) -> Self::Output {
        match self {
            Some(Ok(value)) => Ok(Some(value)),
            Some(Err(err)) => Err(err),
            None => Ok(None),
        }
    }
}

pub trait UntangleOk {
    type Output;
    fn untangle_ok(self) -> Self::Output;
}

impl<T, E> UntangleOk for Option<Result<T, E>> {
    type Output = Option<T>;
    fn untangle_ok(self) -> Self::Output {
        self.and_then(|res| res.ok())
    }
}
