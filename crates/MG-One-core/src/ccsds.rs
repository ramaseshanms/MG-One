//! Zero-copy CCSDS 133.0-B-2 Space Packet Protocol parser.
//!
//! Reference: **CCSDS 133.0-B-2** "Space Packet Protocol", Blue Book,
//! September 2020, available at <https://public.ccsds.org/>.
//!
//! The primary header is 6 octets (48 bits), always big-endian:
//!
//! ```text
//! Octet  Bits  Field
//! 0-1    0-2   Packet Version Number   §4.1.3.1  always 0b000
//!        3     Packet Type             §4.1.3.2  0=TM, 1=TC
//!        4     Secondary Header Flag   §4.1.3.3
//!        5-15  APID                    §4.1.3.4  11 bits
//! 2-3    16-17 Sequence Flags          §4.1.3.4.2
//!        18-31 Packet Sequence Count   §4.1.3.4.3  14 bits
//! 4-5    32-47 Packet Data Length      §4.1.3.5   = data field size − 1
//! ```

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

use nom::{bytes::complete::take, number::complete::be_u16, IResult};

use crate::error::CcsdsError;
use crate::types::Apid;

// ── Field enums ──────────────────────────────────────────────────────────────

/// Packet segmentation flags (CCSDS 133.0-B §4.1.3.4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceFlags {
    /// Continuation segment of a multi-packet user data field.
    Continuation = 0b00,
    /// First segment of a multi-packet user data field.
    FirstSegment = 0b01,
    /// Last segment of a multi-packet user data field.
    LastSegment = 0b10,
    /// Packet is not segmented (most common for science/housekeeping TM).
    Unsegmented = 0b11,
}

impl TryFrom<u8> for SequenceFlags {
    type Error = CcsdsError;
    fn try_from(v: u8) -> Result<Self, CcsdsError> {
        match v {
            0b00 => Ok(Self::Continuation),
            0b01 => Ok(Self::FirstSegment),
            0b10 => Ok(Self::LastSegment),
            0b11 => Ok(Self::Unsegmented),
            _ => Err(CcsdsError::Parse),
        }
    }
}

/// Packet Type field (CCSDS 133.0-B §4.1.3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketType {
    Telemetry = 0,
    Telecommand = 1,
}

impl TryFrom<u8> for PacketType {
    type Error = CcsdsError;
    fn try_from(v: u8) -> Result<Self, CcsdsError> {
        match v {
            0 => Ok(Self::Telemetry),
            1 => Ok(Self::Telecommand),
            _ => Err(CcsdsError::Parse),
        }
    }
}

// ── Header ───────────────────────────────────────────────────────────────────

/// CCSDS Space Packet primary header (6 octets, big-endian).
///
/// Field documentation references CCSDS 133.0-B-2, Table 4-1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacePacketHeader {
    /// Packet Version Number (§4.1.3.1) — always `0b000`.
    pub version: u8,
    /// Packet Type: TM or TC (§4.1.3.2).
    pub packet_type: PacketType,
    /// Secondary Header Flag (§4.1.3.3).
    pub secondary_header_flag: bool,
    /// Application Process Identifier, 11 bits (§4.1.3.4).
    pub apid: Apid,
    /// Sequence Flags (§4.1.3.4.2).
    pub sequence_flags: SequenceFlags,
    /// Packet Sequence Count or Packet Name, 14 bits (§4.1.3.4.3).
    pub sequence_count: u16,
    /// Packet Data Length = (data field size in octets) − 1 (§4.1.3.5).
    pub data_length: u16,
}

impl SpacePacketHeader {
    /// Number of octets in the data field as derived from `data_length`.
    #[inline]
    pub fn data_field_len(&self) -> usize {
        self.data_length as usize + 1
    }

    /// Serialize the header to its 6-octet big-endian wire representation.
    ///
    /// Useful for constructing test vectors and for round-trip property tests.
    pub fn to_bytes(&self) -> [u8; 6] {
        let w0: u16 = ((self.version as u16 & 0x07) << 13)
            | ((self.packet_type as u16 & 0x01) << 12)
            | (if self.secondary_header_flag {
                1u16
            } else {
                0u16
            } << 11)
            | (self.apid.get() & 0x7FF);

        let w1: u16 = ((self.sequence_flags as u16 & 0x03) << 14) | (self.sequence_count & 0x3FFF);

        [
            (w0 >> 8) as u8,
            w0 as u8,
            (w1 >> 8) as u8,
            w1 as u8,
            (self.data_length >> 8) as u8,
            self.data_length as u8,
        ]
    }
}

// ── Packet ───────────────────────────────────────────────────────────────────

/// A parsed CCSDS Space Packet: header plus a **borrowed** data-field slice.
///
/// The lifetime `'a` is tied to the original input buffer; no data is copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacePacket<'a> {
    pub header: SpacePacketHeader,
    /// Raw data-field bytes. Length equals `header.data_field_len()`.
    pub data: &'a [u8],
}

// ── Internal nom parser ───────────────────────────────────────────────────────

/// Nom-level primary-header parser; returns the remaining bytes after the header.
fn nom_header(input: &[u8]) -> IResult<&[u8], SpacePacketHeader> {
    let (input, w0) = be_u16(input)?;
    let (input, w1) = be_u16(input)?;
    let (input, data_length) = be_u16(input)?;

    let version = ((w0 >> 13) & 0x07) as u8;
    let packet_type_raw = ((w0 >> 12) & 0x01) as u8;
    let secondary_hdr_flag = ((w0 >> 11) & 0x01) != 0;
    let apid_raw = w0 & 0x7FF;
    let seq_flags_raw = ((w1 >> 14) & 0x03) as u8;
    let sequence_count = w1 & 0x3FFF;

    // APID is always valid after masking to 11 bits.
    let apid = Apid::new_unchecked(apid_raw);

    let packet_type = PacketType::try_from(packet_type_raw).map_err(|_| {
        nom::Err::Failure(nom::error::Error::new(input, nom::error::ErrorKind::Verify))
    })?;

    let sequence_flags = SequenceFlags::try_from(seq_flags_raw).map_err(|_| {
        nom::Err::Failure(nom::error::Error::new(input, nom::error::ErrorKind::Verify))
    })?;

    Ok((
        input,
        SpacePacketHeader {
            version,
            packet_type,
            secondary_header_flag: secondary_hdr_flag,
            apid,
            sequence_flags,
            sequence_count,
            data_length,
        },
    ))
}

// ── Public API ────────────────────────────────────────────────────────────────

/// Parse one complete CCSDS Space Packet from `input`.
///
/// Returns a [`SpacePacket`] whose `data` field borrows from `input` (zero-copy).
/// The remaining bytes after the packet are discarded; for framing across a
/// stream call this in a loop, slicing off `6 + header.data_field_len()` each
/// iteration.
///
/// # Errors
/// - [`CcsdsError::Incomplete`] — fewer than 6 header bytes.
/// - [`CcsdsError::LengthMismatch`] — data field shorter than header declares.
/// - [`CcsdsError::Parse`] — unrecognised field encoding.
pub fn parse_packet(input: &[u8]) -> Result<SpacePacket<'_>, CcsdsError> {
    if input.len() < 6 {
        return Err(CcsdsError::Incomplete {
            needed: 6 - input.len(),
        });
    }

    let (rest, header) = nom_header(input).map_err(|_| CcsdsError::Parse)?;

    let expected = header.data_field_len();
    if rest.len() < expected {
        return Err(CcsdsError::LengthMismatch {
            expected,
            actual: rest.len(),
        });
    }

    Ok(SpacePacket {
        data: &rest[..expected],
        header,
    })
}

/// Nom-compatible entry point — returns `IResult<&[u8], SpacePacket>` for use
/// inside larger nom combinator chains.
pub fn nom_parse_packet(input: &[u8]) -> IResult<&[u8], SpacePacket<'_>> {
    let (rest, header) = nom_header(input)?;
    let expected = header.data_field_len();
    let (rest, data) = take(expected)(rest)?;
    Ok((rest, SpacePacket { header, data }))
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // Helper: build a complete packet buffer from a header + arbitrary data.
    fn make_packet_buf(h: &SpacePacketHeader, payload: &[u8]) -> Vec<u8> {
        let mut buf = h.to_bytes().to_vec();
        buf.extend_from_slice(payload);
        buf
    }

    // ── Property-based round-trip ─────────────────────────────────────────

    proptest! {
        /// Serialise an arbitrary valid header to bytes, parse it back, and
        /// assert field-level equality.
        #[test]
        fn roundtrip_header(
            apid        in 0u16..=0x7FFu16,
            seq_count   in 0u16..=0x3FFFu16,
            data_length in 0u16..=255u16,
            shf         in proptest::bool::ANY,
        ) {
            let header = SpacePacketHeader {
                version:               0,
                packet_type:           PacketType::Telemetry,
                secondary_header_flag: shf,
                apid:                  Apid::new(apid).unwrap(),
                sequence_flags:        SequenceFlags::Unsegmented,
                sequence_count:        seq_count,
                data_length,
            };

            // Build a complete packet (header + zero-filled data field).
            let payload = vec![0u8; header.data_field_len()];
            let buf = make_packet_buf(&header, &payload);

            let pkt = parse_packet(&buf).unwrap();
            prop_assert_eq!(pkt.header.version,               header.version);
            prop_assert_eq!(pkt.header.apid.get(),            apid);
            prop_assert_eq!(pkt.header.sequence_count,        seq_count);
            prop_assert_eq!(pkt.header.data_length,           data_length);
            prop_assert_eq!(pkt.header.secondary_header_flag, shf);
        }
    }

    // ── Hand-crafted byte-slice tests ─────────────────────────────────────

    /// A known-good TM packet: APID=0x001, unsegmented, count=0, 4-byte data.
    ///
    /// Wire layout (CCSDS 133.0-B Table 4-1):
    ///   w0 = version=0, type=TM, shf=0, apid=1  → 0x0001
    ///   w1 = flags=Unsegmented(0b11), count=0    → 0xC000
    ///   data_length = 3  (data field = 4 bytes)  → 0x0003
    #[test]
    fn known_good_packet() {
        let mut buf: Vec<u8> = vec![0x00, 0x01, 0xC0, 0x00, 0x00, 0x03];
        buf.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);

        let pkt = parse_packet(&buf).unwrap();
        assert_eq!(pkt.header.apid.get(), 1);
        assert_eq!(pkt.header.packet_type, PacketType::Telemetry);
        assert_eq!(pkt.header.sequence_flags, SequenceFlags::Unsegmented);
        assert_eq!(pkt.header.sequence_count, 0);
        assert_eq!(pkt.header.data_length, 3);
        assert_eq!(pkt.data, &[0xDE, 0xAD, 0xBE, 0xEF]);
    }

    /// Secondary-header flag set, TC packet, APID=0x100, count=42.
    #[test]
    fn tc_packet_with_secondary_header() {
        // w0 = version=0, type=TC(1), shf=1, apid=0x100
        //    = 0b000_1_1_00100000000 = 0x1900
        // w1 = FirstSegment(0b01), count=42 → 0b01_00000000101010 = 0x402A
        // data_length = 7 → [0x00, 0x07]
        let mut buf: Vec<u8> = vec![0x19, 0x00, 0x40, 0x2A, 0x00, 0x07];
        buf.extend(vec![0u8; 8]); // data_field_len = 7+1 = 8
        let pkt = parse_packet(&buf).unwrap();
        assert_eq!(pkt.header.packet_type, PacketType::Telecommand);
        assert!(pkt.header.secondary_header_flag);
        assert_eq!(pkt.header.apid.get(), 0x100);
        assert_eq!(pkt.header.sequence_flags, SequenceFlags::FirstSegment);
        assert_eq!(pkt.header.sequence_count, 42);
        assert_eq!(pkt.header.data_field_len(), 8);
    }

    /// Malformed: header declares data_length=100 but buffer has only 2 data bytes.
    #[test]
    fn malformed_data_length() {
        // data_length=100 → data field = 101 bytes needed
        let mut buf: Vec<u8> = vec![0x00, 0x01, 0xC0, 0x00, 0x00, 0x64];
        buf.extend_from_slice(&[0xAB, 0xCD]); // only 2 bytes available
        let err = parse_packet(&buf).unwrap_err();
        assert!(
            matches!(
                err,
                CcsdsError::LengthMismatch {
                    expected: 101,
                    actual: 2
                }
            ),
            "got {err:?}"
        );
    }

    /// Empty input must return Incomplete.
    #[test]
    fn empty_input_is_incomplete() {
        assert!(matches!(
            parse_packet(&[]),
            Err(CcsdsError::Incomplete { .. })
        ));
    }

    /// Five-byte input (one byte short of a header) must return Incomplete.
    #[test]
    fn five_byte_input_is_incomplete() {
        assert!(matches!(
            parse_packet(&[0, 0, 0, 0, 0]),
            Err(CcsdsError::Incomplete { needed: 1 })
        ));
    }

    /// Exact 6-byte header with data_length=0 → 1 data byte → OK if 7 bytes total.
    #[test]
    fn minimal_one_byte_data_field() {
        let buf: Vec<u8> = vec![0x00, 0x01, 0xC0, 0x00, 0x00, 0x00, 0xFF];
        let pkt = parse_packet(&buf).unwrap();
        assert_eq!(pkt.header.data_field_len(), 1);
        assert_eq!(pkt.data, &[0xFF]);
    }

    /// nom_parse_packet leaves remaining bytes untouched.
    #[test]
    fn nom_parse_leaves_remainder() {
        let mut buf: Vec<u8> = vec![0x00, 0x01, 0xC0, 0x00, 0x00, 0x00, 0xAA];
        buf.extend_from_slice(&[0x01, 0x02, 0x03]); // extra trailing bytes
        let (remainder, pkt) = nom_parse_packet(&buf).unwrap();
        assert_eq!(pkt.data, &[0xAA]);
        assert_eq!(remainder, &[0x01, 0x02, 0x03]);
    }
}
