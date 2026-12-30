//! How the writer splits and links the data blocks of a channel group.

use mdf4_rs::blocks::{BlockParse, DataListBlock};
use mdf4_rs::{DataType, DecodedValue, MdfWriter, Result, writer::VecWriter};

/// Enough 12-byte records for three data blocks (each holds at most 4 MiB).
const MULTI_BLOCK_RECORDS: usize = 800_000;

fn record(i: usize) -> [DecodedValue; 2] {
    [
        DecodedValue::Float(i as f64 * 0.001),
        DecodedValue::Float((i % 1000) as f64 * 0.5),
    ]
}

/// Writes one group with an f64 time channel and an f32 value channel.
fn write_group(mut writer: MdfWriter<VecWriter>, records: usize) -> Result<Vec<u8>> {
    writer.init_mdf_file()?;
    let cg = writer.add_channel_group(None, |_| {})?;
    let time = writer.add_channel(&cg, None, |ch| {
        ch.data_type = DataType::FloatLE;
        ch.name = Some("Time".into());
        ch.bit_count = 64;
    })?;
    writer.set_time_channel(&time)?;
    writer.add_channel(&cg, Some(&time), |ch| {
        ch.data_type = DataType::FloatLE;
        ch.name = Some("Value".into());
        ch.bit_count = 32;
    })?;
    writer.start_data_block_for_cg(&cg, 0)?;
    for i in 0..records {
        writer.write_record(&cg, &record(i))?;
    }
    writer.finish_data_block(&cg)?;
    writer.finalize()?;
    Ok(writer.into_inner().into_inner())
}

/// Offsets of all blocks with the given id (blocks are 8-byte aligned).
fn find_blocks(file: &[u8], id: &[u8; 4]) -> Vec<usize> {
    (0..file.len().saturating_sub(24))
        .step_by(8)
        .filter(|&at| &file[at..at + 4] == id)
        .collect()
}

fn read_u64(file: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(file[at..at + 8].try_into().unwrap())
}

#[test]
fn data_list_equal_length_excludes_block_header() -> Result<()> {
    let file = write_group(MdfWriter::in_memory(), MULTI_BLOCK_RECORDS)?;

    let lists = find_blocks(&file, b"##DL");
    assert_eq!(lists.len(), 1);
    let list = DataListBlock::from_bytes(&file[lists[0]..])?;
    assert_eq!(list.data_block_addrs.len(), 3);

    let first_block_length = read_u64(&file, list.data_block_addrs[0] as usize + 8);
    assert_eq!(list.equal_length, Some(first_block_length - 24));
    Ok(())
}
