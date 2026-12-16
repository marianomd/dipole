use ferrite_app::chan::{channel, ChanWrite, ChannelStore, NO_ZONE};
use ferrite_app::data::NoData;
use ferrite_app::slot::DEFAULT_CFG;
use ferrite_store::{block, sim::SimFlash, FlashStore, Nor, Result};

struct Queued(SimFlash);

impl Nor for Queued {
    const QUEUED_WRITES: bool = true;
    fn read(&mut self, at: u32, out: &mut [u8]) -> Result { self.0.read(at, out) }
    fn start_program(&mut self, at: u32, data: &[u8]) -> Result { self.0.start_program(at, data) }
    fn start_erase(&mut self, at: u32) -> Result { self.0.start_erase(at) }
    fn busy(&mut self) -> Result<bool> { self.0.busy() }
    fn pause() {}
    async fn pause_async() {}
}

#[test]
fn a_queued_driver_never_runs_channel_writes_on_the_calling_ui_path() {
    let s=FlashStore::mount(Queued(SimFlash::new()),NoData);
    while let Some(job)=s.next_job() { assert!(block(s.run(job))) }
    s.set_deferred(false); // the hardware ownership policy remains enforced
    assert!(s.get(99).is_none());
    assert!(s.queue_write(ChanWrite::Put {ch:channel(99,NO_ZONE,14_652_000,"Queued",DEFAULT_CFG),from:None}));
    assert!(s.has_jobs());
    assert!(s.get(99).is_none(),"the caller only queues the write");
    while let Some(job)=s.next_job() { assert!(block(s.run(job))) }
    assert_eq!(s.get(99).unwrap().name(),b"Queued");
    assert!(s.idle());
}
