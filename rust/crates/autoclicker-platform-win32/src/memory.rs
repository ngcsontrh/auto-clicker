use autoclicker_core::ProcessMemory;
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};

pub struct Win32ProcessMemory;

impl ProcessMemory for Win32ProcessMemory {
    fn trim_working_set(&self) -> bool {
        unsafe {
            let handle = GetCurrentProcess();
            SetProcessWorkingSetSize(handle, usize::MAX, usize::MAX).is_ok()
        }
    }
}
