pub fn normalized_to_pixel(value: i32, size: u32) -> Result<u32, String> {
    if !(0..=1000).contains(&value) {
        return Err(format!("coordinate {value} is outside 0-1000"));
    }
    if size == 0 {
        return Err("frame size is zero".into());
    }
    let pixel = ((value as u64) * (size as u64 - 1) + 500) / 1000;
    Ok(pixel as u32)
}

pub fn pixel_to_normalized(pixel: u32, size: u32) -> Result<i32, String> {
    if size <= 1 {
        return Ok(0);
    }
    if pixel >= size {
        return Err(format!("pixel {pixel} is outside frame size {size}"));
    }
    Ok(((pixel as u64) * 1000 / (size as u64 - 1)) as i32)
}

pub fn convert_point(x: i32, y: i32, frame_w: u32, frame_h: u32) -> Result<(u32, u32), String> {
    Ok((
        normalized_to_pixel(x, frame_w)?,
        normalized_to_pixel(y, frame_h)?,
    ))
}
