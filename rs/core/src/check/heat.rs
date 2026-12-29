//! The temperature of the graphics cards, from where the Task Manager takes it.

use std::ffi::c_void;

use windows::Wdk::Graphics::Direct3D::{
    D3DKMT_ADAPTER_PERFDATA, D3DKMT_CLOSEADAPTER, D3DKMT_OPENADAPTERFROMLUID,
    D3DKMT_QUERYADAPTERINFO, D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo,
    KMTQAITYPE_ADAPTERPERFDATA,
};
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};

use super::read::text;

/// Name and degrees of each card that says them.
pub(super) fn of_cards() -> Vec<(String, u32)> {
    // SAFETY: no pointers of ours.
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return Vec::new() };
    // SAFETY: the factory is alive, and it says when there are no more.
    let all = (0..).map_while(|index| unsafe { factory.EnumAdapters1(index) }.ok());
    // SAFETY: the adapter is alive.
    let about = all.filter_map(|adapter| unsafe { adapter.GetDesc1() }.ok());
    about.filter_map(|about| Some((text(&about.Description), one(about.AdapterLuid)?))).collect()
}

pub(crate) fn one(card: LUID) -> Option<u32> {
    let mut open = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: card, hAdapter: 0 };
    let mut data = D3DKMT_ADAPTER_PERFDATA::default();
    // SAFETY: each structure lives through its call and says its size, and the card is closed once.
    let done = unsafe {
        D3DKMTOpenAdapterFromLuid(&mut open).ok().ok()?;
        let mut question = D3DKMT_QUERYADAPTERINFO {
            hAdapter: open.hAdapter,
            Type: KMTQAITYPE_ADAPTERPERFDATA,
            pPrivateDriverData: (&raw mut data).cast::<c_void>(),
            PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
        };
        let done = D3DKMTQueryAdapterInfo(&mut question);
        let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: open.hAdapter });
        done
    };
    // in tenths of a degree. A driver that does not know it says 0
    let degrees = data.Temperature / 10;
    (done.is_ok() && (10..=130).contains(&degrees)).then_some(degrees)
}
