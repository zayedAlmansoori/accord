//! A private Windows job for each local gateway and its descendants.
use anyhow::{ensure, Result};
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    process::Child,
    ptr::null,
};
use windows_sys::Win32::System::JobObjects::*;
pub fn attach(child: &Child) -> Result<OwnedHandle> {
    // SAFETY: non-inheritable, unnamed handle. The returned owner closes it
    // exactly once. The child handle and limit struct outlive both API calls.
    unsafe {
        let raw = CreateJobObjectW(null(), null());
        ensure!(!raw.is_null(), "job creation");
        let owner = OwnedHandle::from_raw_handle(raw);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        ensure!(
            SetInformationJobObject(
                raw,
                JobObjectExtendedLimitInformation,
                std::ptr::from_ref(&info).cast(),
                std::mem::size_of_val(&info) as u32
            ) != 0,
            "job configuration"
        );
        ensure!(
            AssignProcessToJobObject(raw, child.as_raw_handle()) != 0,
            "job membership"
        );
        Ok(owner)
    }
}
