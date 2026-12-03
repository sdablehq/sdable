use super::{InvokeError, InvokeResponseBody, IpcResponse, Resolver, Runtime, serialize_response};
use std::future::Future;

pub struct ResponseTag;
pub trait ResponseKind {
    fn blocking_kind(&self) -> ResponseTag {
        ResponseTag
    }
    fn async_kind(&self) -> ResponseTag {
        ResponseTag
    }
}
impl<T: IpcResponse> ResponseKind for &T {}
impl ResponseTag {
    pub fn block<R: Runtime, T: IpcResponse>(self, value: T, resolver: Resolver<R>) {
        resolver.respond(Ok(value));
    }
    pub async fn future<T: IpcResponse>(self, value: T) -> Result<InvokeResponseBody, InvokeError> {
        serialize_response(value)
    }
}

pub struct ResultTag;
pub trait ResultKind {
    fn blocking_kind(&self) -> ResultTag {
        ResultTag
    }
    fn async_kind(&self) -> ResultTag {
        ResultTag
    }
}
impl<T: IpcResponse, E: Into<InvokeError>> ResultKind for Result<T, E> {}
impl ResultTag {
    pub fn block<R: Runtime, T: IpcResponse, E: Into<InvokeError>>(
        self,
        value: Result<T, E>,
        resolver: Resolver<R>,
    ) {
        resolver.respond(value.map_err(Into::into));
    }
    pub async fn future<T: IpcResponse, E: Into<InvokeError>>(
        self,
        value: Result<T, E>,
    ) -> Result<InvokeResponseBody, InvokeError> {
        value.map_err(Into::into).and_then(serialize_response)
    }
}

pub struct FutureTag;
pub trait FutureKind {
    fn async_kind(&self) -> FutureTag {
        FutureTag
    }
}
impl<T: IpcResponse, F: Future<Output = T>> FutureKind for &F {}
impl FutureTag {
    pub async fn future<T: IpcResponse, F: Future<Output = T> + Send + 'static>(
        self,
        value: F,
    ) -> Result<InvokeResponseBody, InvokeError> {
        serialize_response(value.await)
    }
}

pub struct ResultFutureTag;
pub trait ResultFutureKind {
    fn async_kind(&self) -> ResultFutureTag {
        ResultFutureTag
    }
}
impl<T: IpcResponse, E: Into<InvokeError>, F: Future<Output = Result<T, E>>> ResultFutureKind
    for F
{
}
impl ResultFutureTag {
    pub async fn future<
        T: IpcResponse,
        E: Into<InvokeError>,
        F: Future<Output = Result<T, E>> + Send,
    >(
        self,
        value: F,
    ) -> Result<InvokeResponseBody, InvokeError> {
        value.await.map_err(Into::into).and_then(serialize_response)
    }
}
