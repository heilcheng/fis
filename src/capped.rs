//! Downloads with a size limit that is enforced while the body streams in. A server that
//! sends more than it should is cut off at the limit instead of filling memory first.
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::*;
use std::sync::Mutex;

type Done = Box<dyn FnOnce(Option<Vec<u8>>) + Send>;

pub struct State {
    limit: usize,
    fine: Mutex<bool>,
    body: Mutex<Vec<u8>>,
    done: Mutex<Option<Done>>,
}

define_class!(
    #[unsafe(super=NSObject)]
    #[name="FisCappedFetch"]
    #[ivars=State]
    struct Capped;
    unsafe impl NSObjectProtocol for Capped {}
    unsafe impl NSURLSessionDelegate for Capped {}
    unsafe impl NSURLSessionTaskDelegate for Capped {
        #[unsafe(method(URLSession:task:didCompleteWithError:))]
        fn complete(&self, session: &NSURLSession, _: &NSURLSessionTask, error: Option<&NSError>) {
            let state = self.ivars();
            let body = std::mem::take(&mut *state.body.lock().unwrap());
            let keep = error.is_none() && *state.fine.lock().unwrap() && !body.is_empty();
            if let Some(done) = state.done.lock().unwrap().take() {
                done(keep.then_some(body));
            }
            // The session holds its delegate until it is invalidated.
            session.finishTasksAndInvalidate();
        }
    }
    unsafe impl NSURLSessionDataDelegate for Capped {
        #[unsafe(method(URLSession:dataTask:didReceiveResponse:completionHandler:))]
        unsafe fn response(
            &self,
            _: &NSURLSession,
            _: &NSURLSessionDataTask,
            response: &NSURLResponse,
            handler: &block2::DynBlock<dyn Fn(NSURLSessionResponseDisposition)>,
        ) {
            let state = self.ivars();
            let ok = response.downcast_ref::<NSHTTPURLResponse>().is_some_and(|r| r.statusCode() == 200);
            // A declared length over the limit is refused before any body is read.
            let declared = response.expectedContentLength();
            let fine = ok && (declared < 0 || declared as u64 <= state.limit as u64);
            *state.fine.lock().unwrap() = fine;
            handler.call((if fine { NSURLSessionResponseDisposition::Allow } else { NSURLSessionResponseDisposition::Cancel },));
        }
        #[unsafe(method(URLSession:dataTask:didReceiveData:))]
        fn data(&self, _: &NSURLSession, task: &NSURLSessionDataTask, data: &NSData) {
            let state = self.ivars();
            let mut body = state.body.lock().unwrap();
            if body.len() + data.len() > state.limit {
                *state.fine.lock().unwrap() = false;
                body.clear();
                task.cancel();
                return;
            }
            body.extend_from_slice(&data.to_vec());
        }
    }
);

/// Fetch `url` with an ephemeral session, giving `done` the body when the server answered
/// 200 and sent at most `limit` bytes. `done` runs on a background queue.
pub fn get(url: &NSURL, limit: usize, done: impl FnOnce(Option<Vec<u8>>) + Send + 'static) {
    let state = State { limit, fine: Mutex::new(false), body: Mutex::new(Vec::new()), done: Mutex::new(Some(Box::new(done))) };
    let delegate: Retained<Capped> = unsafe { msg_send![super(Capped::alloc().set_ivars(state)), init] };
    let session = unsafe {
        NSURLSession::sessionWithConfiguration_delegate_delegateQueue(
            &NSURLSessionConfiguration::ephemeralSessionConfiguration(),
            Some(ProtocolObject::from_ref(&*delegate)),
            None,
        )
    };
    session.dataTaskWithURL(url).resume();
}
