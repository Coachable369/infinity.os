//! Login-only amplitude monitoring. No recognition, identity proof, storage or desktop authority.
pub trait Backend {
    // ------------------------=
    // FUNC: open
    // DESC: Opens a bounded meter lease only when no other workflow owns capture.
    // ------------------=
    fn open(&mut self, until:u64)->Option<u64>;
    // ------------------------=
    // FUNC: renew
    // DESC: Renews an existing lease and discards samples without retaining audio.
    // ------------------=
    fn renew(&mut self, cap:u64)->bool;
    // ------------------------=
    // FUNC: close
    // DESC: Releases only the meter's microphone and authority.
    // ------------------=
    fn close(&mut self,cap:u64);
}
pub struct Meter {account:Option<[u8;16]>,cap:Option<u64>,until:u64,next:u64}
impl Meter {
    // ------------------------=
    // FUNC: new
    // DESC: Starts with no capture authority or cached account.
    // ------------------=
    pub const fn new()->Self{Self{account:None,cap:None,until:0,next:0}}
    // ------------------------=
    // FUNC: stop
    // DESC: Clears account ownership and releases a lease exactly once.
    // ------------------=
    pub fn stop(&mut self,b:&mut impl Backend){if let Some(cap)=self.cap.take(){b.close(cap);}self.account=None;}
    // ------------------------=
    // FUNC: poll
    // DESC: Meters a visible login account independent of enrollment; bounds retries and capture lifetimes.
    // ------------------=
    pub fn poll(&mut self,account:Option<[u8;16]>,now:u64,b:&mut impl Backend){
        if account!=self.account {self.stop(b);self.account=account;self.next=0;}
        if account.is_none()||now<self.next{return;}
        if let Some(cap)=self.cap {
            if now>=self.until {
                b.close(cap);self.until=now.saturating_add(30_000_000_000);
                self.cap=b.open(self.until);self.next=now.saturating_add(500_000_000);
            }else if !b.renew(cap){b.close(cap);self.cap=None;self.next=now.saturating_add(500_000_000);}
            else{self.next=now.saturating_add(250_000_000);}
        }else{
            self.until=now.saturating_add(30_000_000_000);
            self.cap=b.open(self.until);self.next=now.saturating_add(500_000_000);
        }
    }
}
#[cfg(not(test))]
mod native {
    use super::*;
    use crate::runtime::{self,execution::SecurityIdentity};
    const OWNER:SecurityIdentity=SecurityIdentity(*b"LOGINMETER\0\0\0\0\0\0");
    static mut METER:Meter=Meter::new();
    struct Device;
    impl Backend for Device {
        // ------------------------=
        // FUNC: open
        // DESC: Grants only local audio input, with no identity or speech capability.
        // ------------------=
        fn open(&mut self,until:u64)->Option<u64>{
            let status=crate::drivers::audio::capture_status()?;
            if status.state==runtime::audio::CaptureState::Recording{return None;}
            if !crate::drivers::audio::capture_available(){return None;}
            let cap=runtime::with_runtime(|r|r.capabilities.grant(runtime::capability::CapabilityType::AudioInput,
                0,1,0,OWNER,OWNER,Some(until/1_000_000_000),0).ok()).flatten()?;
            if crate::drivers::audio::capture(OWNER,cap){Some(cap)}else{self.close(cap);None}
        }
        // ------------------------=
        // FUNC: renew
        // DESC: Keeps DMA alive and discards all samples; display reads only the independent peak meter.
        // ------------------=
        fn renew(&mut self,cap:u64)->bool{
            crate::drivers::audio::renew_capture(OWNER,cap)
                && crate::drivers::audio::discard_capture_pending(OWNER)==Some(true)
        }
        // ------------------------=
        // FUNC: close
        // DESC: Revokes the bounded lease even if device-lock contention defers physical stop to its next poll.
        // ------------------=
        fn close(&mut self,cap:u64){
            crate::drivers::audio::stop_capture(OWNER);
            runtime::with_runtime(|r|{let _=r.capabilities.retire_leaf(cap,OWNER);});
        }
    }
    // ------------------------=
    // FUNC: poll
    // DESC: Advances display-only capture for the selected login account.
    // ------------------=
    pub fn poll(account:Option<runtime::identity::StableId>){unsafe{
        (&mut *core::ptr::addr_of_mut!(METER)).poll(account.map(|a|a.0),
            runtime::ai::qwen::workers::clock_ns(),&mut Device);
    }}
    // ------------------------=
    // FUNC: stop
    // DESC: Yields capture before biometric sign-in or desktop entry.
    // ------------------=
    pub fn stop(){unsafe{(&mut *core::ptr::addr_of_mut!(METER)).stop(&mut Device);}}
    // ------------------------=
    // FUNC: peak
    // DESC: Exposes fresh amplitude without reading or retaining microphone samples.
    // ------------------=
    pub fn peak()->Option<u16>{crate::drivers::audio::take_meter_peak_for(OWNER)}
}
#[cfg(not(test))] pub use native::{poll,stop,peak};
#[cfg(test)] mod tests {
    use super::*;
    #[derive(Default)] struct Mic{opens:u32,closes:u32,renewals:u32,busy:bool,fail:bool}
    impl Backend for Mic {
        // ------------------------=
        // FUNC: open
        // DESC: Models exclusive microphone admission.
        // ------------------=
        fn open(&mut self,_:u64)->Option<u64>{if self.busy {None}else{self.opens+=1;Some(self.opens as u64)}}
        // ------------------------=
        // FUNC: renew
        // DESC: Models capability revocation.
        // ------------------=
        fn renew(&mut self,_:u64)->bool{self.renewals+=1;!self.fail}
        // ------------------------=
        // FUNC: close
        // DESC: Counts authority release.
        // ------------------=
        fn close(&mut self,_:u64){self.closes+=1;}
    }
    // ------------------------=
    // FUNC: enrollment_independent_lifecycle
    // DESC: Verifies metering, account switching, login exit and biometric ownership without any enrollment flag.
    // ------------------=
    #[test] fn enrollment_independent_lifecycle(){
        let(mut m,mut b)=(Meter::new(),Mic::default());
        m.poll(Some([1;16]),0,&mut b);assert_eq!(b.opens,1);
        m.poll(Some([1;16]),600_000_000,&mut b);assert_eq!(b.renewals,1);
        m.poll(Some([2;16]),700_000_000,&mut b);assert_eq!((b.opens,b.closes),(2,1));
        m.poll(None,800_000_000,&mut b);m.poll(None,900_000_000,&mut b);assert_eq!(b.closes,2);
        b.busy=true;m.poll(Some([1;16]),1_000_000_000,&mut b);assert_eq!(b.opens,2);
        b.busy=false;m.poll(Some([1;16]),1_600_000_000,&mut b);assert_eq!(b.opens,3);
        b.fail=true;m.poll(Some([1;16]),2_200_000_000,&mut b);assert_eq!(b.closes,3);
        m.poll(Some([1;16]),2_200_000_001,&mut b);assert_eq!(b.opens,3);
        b.fail=false;m.poll(Some([1;16]),3_000_000_000,&mut b);
        m.poll(Some([1;16]),33_000_000_000,&mut b);assert_eq!((b.opens,b.closes),(5,4));
        m.stop(&mut b);m.stop(&mut b);assert_eq!(b.closes,5);
    }
}
