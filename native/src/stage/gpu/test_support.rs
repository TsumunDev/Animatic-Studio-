//! Headless GPU setup and readback for opt-in stage tests.
use super::{RenderState, Scene, View, egui, w};
use std::{
    sync::Arc,
    task::{Context, Poll, Wake, Waker},
    thread,
    time::{Duration, Instant},
};

struct TestThread(thread::Thread);

impl Wake for TestThread {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

pub(in crate::stage) fn renderer() -> RenderState {
    let instance = w::Instance::new(w::InstanceDescriptor::new_without_display_handle_from_env());
    let config = Default::default();
    let mut setup = std::pin::pin!(RenderState::create(
        &config,
        &instance,
        None,
        Default::default(),
    ));
    let waker = Waker::from(Arc::new(TestThread(thread::current())));
    let mut cx = Context::from_waker(&waker);
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Poll::Ready(state) = setup.as_mut().poll(&mut cx) {
            return state.expect("a headless wgpu adapter is required for this opt-in");
        }
        assert!(Instant::now() < deadline, "wgpu setup timed out");
        thread::park_timeout(Duration::from_millis(100));
    }
}

pub(in crate::stage) fn capture_frame(
    scene: &mut Scene,
    ctx: &egui::Context,
    view: View,
) -> ([u32; 2], Vec<u8>) {
    let capture = scene.capture(ctx, view).unwrap();
    loop {
        if let Some(pixels) = capture.poll(ctx).unwrap() {
            return (capture.size, pixels);
        }
        thread::sleep(Duration::from_millis(2));
    }
}
