use quinn::congestion::{BbrConfig, Controller, ControllerFactory};
use quinn_proto::RttEstimator;
use std::{any::Any, sync::Arc, time::Instant};

const LEAST: u64 = 64 << 10;

pub struct Paces;

struct Pace(Box<dyn Controller>);

impl ControllerFactory for Paces {
    fn build(self: Arc<Self>, now: Instant, mtu: u16) -> Box<dyn Controller> {
        Box::new(Pace(Arc::new(BbrConfig::default()).build(now, mtu)))
    }
}

impl Controller for Pace {
    fn on_sent(&mut self, now: Instant, bytes: u64, last: u64) {
        self.0.on_sent(now, bytes, last);
    }

    fn on_ack(&mut self, now: Instant, sent: Instant, bytes: u64, idle: bool, rtt: &RttEstimator) {
        self.0.on_ack(now, sent, bytes, idle, rtt);
    }

    fn on_end_acks(&mut self, now: Instant, flying: u64, idle: bool, last: Option<u64>) {
        self.0.on_end_acks(now, flying, idle, last);
    }

    fn on_congestion_event(&mut self, now: Instant, sent: Instant, lasting: bool, lost: u64) {
        self.0.on_congestion_event(now, sent, lasting, lost);
    }

    fn on_mtu_update(&mut self, mtu: u16) {
        self.0.on_mtu_update(mtu);
    }

    fn window(&self) -> u64 {
        self.0.window().max(LEAST)
    }

    fn clone_box(&self) -> Box<dyn Controller> {
        Box::new(Self(self.0.clone_box()))
    }

    fn initial_window(&self) -> u64 {
        self.0.initial_window()
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}
