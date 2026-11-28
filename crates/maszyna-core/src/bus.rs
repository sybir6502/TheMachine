//! Interfejs magistrali widzianej przez CPU (64 KB przestrzeni adresowej).

pub trait Bus {
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, val: u8);
}

/// Płaska pamięć 64 KB bez urządzeń – przydatna w testach CPU.
pub struct FlatBus<'a>(pub &'a mut [u8; 0x10000]);

impl Bus for FlatBus<'_> {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[addr as usize]
    }
    fn write(&mut self, addr: u16, val: u8) {
        self.0[addr as usize] = val;
    }
}
