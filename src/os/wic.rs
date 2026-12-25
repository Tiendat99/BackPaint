use anyhow::{Result, anyhow};
use image::DynamicImage;

/// Decodes image formats not natively handled by pure-Rust `image` (such as AVIF/HEIF)
/// using Windows Imaging Component (WIC) codecs installed on the machine.
#[cfg(target_os = "windows")]
pub fn decode_image_via_wic(bytes: &[u8]) -> Result<DynamicImage> {
    use image::RgbaImage;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory,
        WICDecodeMetadataCacheOnDemand, WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::UI::Shell::SHCreateMemStream;

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let stream = SHCreateMemStream(Some(bytes))
            .ok_or_else(|| anyhow!("SHCreateMemStream thất bại"))?;
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| anyhow!("WIC factory init lỗi: {e}"))?;
        let decoder = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .map_err(|e| anyhow!("WIC không nhận dạng được định dạng ảnh: {e}"))?;
        let frame = decoder.GetFrame(0).map_err(|e| anyhow!("WIC GetFrame lỗi: {e}"))?;
        let mut width = 0u32;
        let mut height = 0u32;
        frame.GetSize(&mut width, &mut height)?;
        if width == 0 || height == 0 {
            return Err(anyhow!("WIC trả về kích thước 0"));
        }

        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppRGBA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;

        let stride = width * 4;
        let mut buf = vec![0u8; (stride * height) as usize];
        converter.CopyPixels(std::ptr::null(), stride, &mut buf)?;
        let rgba = RgbaImage::from_raw(width, height, buf)
            .ok_or_else(|| anyhow!("WIC buffer mismatch"))?;
        Ok(DynamicImage::ImageRgba8(rgba))
    }
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
pub fn decode_image_via_wic(_bytes: &[u8]) -> Result<DynamicImage> {
    Err(anyhow!("WIC is only available on Windows"))
}
