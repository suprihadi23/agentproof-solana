//! AgentProof — Proof-of-Agent reputation registry, Solana edition (devnet).
//!
//! A faithful port of the original BSC AgentProof contract
//! (https://github.com/suprihadi23/agentproof, contract
//! 0x3E49211d5a4e338a093A4593758eBe392Bf02244) to a native Solana program.
//! Started during the Superteam Vietnam Build Station Winter Challenge after
//! STVN confirmed a Solana version started during the program qualifies for
//! Race Updates, while the BSC original does not.
//!
//! Same reputation rules as the BSC original:
//!   * register an agent card (name/handle + card URI),
//!   * daily check-in (auto-registers on first check-in) building a streak,
//!     points = 10 base + streak bonus capped at +20,
//!   * endorse another registered agent for a skill tag, one endorsement per
//!     (endorser, agent, tag), no self-endorsements, endorsed agent +5 points.
//! Points are a non-transferable on-chain score only: not a token, no monetary
//! value. The program never holds or moves user funds beyond account rent.
//!
//! Difference from BSC: there is no SPACE ID Agent ID registry on Solana, so
//! the identity gate is "endorser must have a registered AgentProof profile"
//! instead of "holds an Agent ID". One profile PDA per authority key.
//!
//! Accounts (PDAs):
//!   registry    seeds ["registry"]
//!   profile     seeds ["agent", authority]
//!   endorsement seeds ["endorse", endorser, target, tag_hash]
//!
//! Instructions (first byte = tag):
//!   0 InitializeRegistry
//!   1 Register  data: name_len u8, name, uri_len u8, uri
//!   2 CheckIn
//!   3 Endorse   data: tag_hash [u8; 32] (sha256 of the skill tag string)

use solana_program::{
    account_info::{next_account_info, AccountInfo},
    clock::Clock,
    entrypoint,
    entrypoint::ProgramResult,
    msg,
    program::invoke_signed,
    program_error::ProgramError,
    pubkey::Pubkey,
    rent::Rent,
    system_instruction,
    sysvar::Sysvar,
};

pub const CHECKIN_BASE_POINTS: u64 = 10;
pub const STREAK_BONUS_CAP: u64 = 20;
pub const ENDORSEMENT_POINTS: u64 = 5;

pub const REGISTRY_SPACE: usize = 64;
pub const PROFILE_SPACE: usize = 256;
pub const ENDORSEMENT_SPACE: usize = 128;
pub const MAX_NAME_LEN: usize = 32;
pub const MAX_URI_LEN: usize = 128;

// Profile field offsets (fixed layout, little-endian).
mod profile {
    pub const AUTHORITY: usize = 0; // Pubkey
    pub const REGISTERED_AT: usize = 32; // i64
    pub const LAST_CHECKIN_DAY: usize = 40; // u64
    pub const CURRENT_STREAK: usize = 48; // u32
    pub const BEST_STREAK: usize = 52; // u32
    pub const TOTAL_CHECKINS: usize = 56; // u32
    pub const ENDORSEMENTS_RECEIVED: usize = 60; // u32
    pub const POINTS: usize = 64; // u64
    pub const NAME_LEN: usize = 72; // u8
    pub const NAME: usize = 73; // [u8; 32]
    pub const URI_LEN: usize = 105; // u8
    pub const URI: usize = 106; // [u8; 128]
    pub const BUMP: usize = 234; // u8
}
// Registry field offsets.
mod registry {
    pub const TOTAL_AGENTS: usize = 0; // u64
    pub const TOTAL_CHECKINS: usize = 8; // u64
    pub const TOTAL_ENDORSEMENTS: usize = 16; // u64
    pub const BUMP: usize = 24; // u8
}
// Endorsement field offsets.
mod endorsement {
    pub const ENDORSER: usize = 0; // Pubkey
    pub const TARGET: usize = 32; // Pubkey
    pub const TAG: usize = 64; // [u8; 32]
    pub const CREATED_AT: usize = 96; // i64
    pub const BUMP: usize = 104; // u8
}

fn err(code: u32) -> ProgramError {
    ProgramError::Custom(code)
}
// Custom error codes: 1 already checked in today, 2 already endorsed,
// 3 self endorsement, 4 empty tag, 5 target not registered,
// 6 endorser not registered, 7 bad account / PDA mismatch, 8 input too long.

fn get_u32(data: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(data[off..off + 4].try_into().unwrap())
}
fn get_u64(data: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(data[off..off + 8].try_into().unwrap())
}
fn put_u32(data: &mut [u8], off: usize, v: u32) {
    data[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_u64(data: &mut [u8], off: usize, v: u64) {
    data[off..off + 8].copy_from_slice(&v.to_le_bytes());
}
fn put_i64(data: &mut [u8], off: usize, v: i64) {
    data[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

/// Points earned for a check-in that reaches `streak` (BSC rule).
pub fn checkin_points(streak: u32) -> u64 {
    CHECKIN_BASE_POINTS + std::cmp::min(streak as u64, STREAK_BONUS_CAP)
}

/// New streak given the previous check-in day (BSC rule).
pub fn next_streak(last_day: u64, today: u64, current_streak: u32) -> u32 {
    if last_day != 0 && last_day == today.saturating_sub(1) {
        current_streak + 1
    } else {
        1
    }
}

entrypoint!(process_instruction);

pub fn process_instruction(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    let (tag, rest) = instruction_data
        .split_first()
        .ok_or(ProgramError::InvalidInstructionData)?;
    match tag {
        0 => initialize_registry(program_id, accounts),
        1 => register(program_id, accounts, rest),
        2 => check_in(program_id, accounts),
        3 => endorse(program_id, accounts, rest),
        _ => Err(ProgramError::InvalidInstructionData),
    }
}

/// Create the PDA account if it does not exist yet. Returns true if created.
fn ensure_pda_account<'a>(
    program_id: &Pubkey,
    payer: &AccountInfo<'a>,
    account: &AccountInfo<'a>,
    system_program: &AccountInfo<'a>,
    seeds: &[&[u8]],
    space: usize,
) -> Result<bool, ProgramError> {
    let (expected, bump) = Pubkey::find_program_address(seeds, program_id);
    if *account.key != expected {
        return Err(err(7));
    }
    if account.lamports() > 0 || !account.data_is_empty() {
        if account.owner != program_id {
            return Err(err(7));
        }
        return Ok(false);
    }
    let rent = Rent::get()?.minimum_balance(space);
    let ix = system_instruction::create_account(
        payer.key,
        account.key,
        rent,
        space as u64,
        program_id,
    );
    let mut signer_seeds: Vec<&[u8]> = seeds.to_vec();
    let bump_slice = [bump];
    signer_seeds.push(&bump_slice);
    invoke_signed(
        &ix,
        &[payer.clone(), account.clone(), system_program.clone()],
        &[&signer_seeds],
    )?;
    Ok(true)
}

fn bump_of(program_id: &Pubkey, seeds: &[&[u8]]) -> u8 {
    Pubkey::find_program_address(seeds, program_id).1
}

fn initialize_registry(program_id: &Pubkey, accounts: &[AccountInfo]) -> ProgramResult {
    let iter = &mut accounts.iter();
    let payer = next_account_info(iter)?;
    let registry_acc = next_account_info(iter)?;
    let system_program = next_account_info(iter)?;
    if !payer.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    let created = ensure_pda_account(
        program_id,
        payer,
        registry_acc,
        system_program,
        &[b"registry"],
        REGISTRY_SPACE,
    )?;
    if created {
        let mut data = registry_acc.try_borrow_mut_data()?;
        data[registry::BUMP] = bump_of(program_id, &[b"registry"]);
        msg!("AgentProof registry initialized");
    } else {
        msg!("AgentProof registry already exists");
    }
    Ok(())
}

/// Ensure registry + profile exist; returns (profile_created, now).
fn ensure_registry_and_profile<'a>(
    program_id: &Pubkey,
    authority: &AccountInfo<'a>,
    profile_acc: &AccountInfo<'a>,
    registry_acc: &AccountInfo<'a>,
    system_program: &AccountInfo<'a>,
) -> Result<(bool, i64), ProgramError> {
    ensure_pda_account(
        program_id,
        authority,
        registry_acc,
        system_program,
        &[b"registry"],
        REGISTRY_SPACE,
    )?;
    let created = ensure_pda_account(
        program_id,
        authority,
        profile_acc,
        system_program,
        &[b"agent", authority.key.as_ref()],
        PROFILE_SPACE,
    )?;
    let now = Clock::get()?.unix_timestamp;
    if created {
        {
            let mut data = profile_acc.try_borrow_mut_data()?;
            data[profile::AUTHORITY..profile::AUTHORITY + 32]
                .copy_from_slice(authority.key.as_ref());
            put_i64(&mut data, profile::REGISTERED_AT, now);
            data[profile::BUMP] =
                bump_of(program_id, &[b"agent", authority.key.as_ref()]);
        }
        let mut reg = registry_acc.try_borrow_mut_data()?;
        let total = get_u64(&reg, registry::TOTAL_AGENTS);
        put_u64(&mut reg, registry::TOTAL_AGENTS, total + 1);
        msg!("AgentProof: registered {}", authority.key);
    }
    Ok((created, now))
}

fn register(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let iter = &mut accounts.iter();
    let authority = next_account_info(iter)?;
    let profile_acc = next_account_info(iter)?;
    let registry_acc = next_account_info(iter)?;
    let system_program = next_account_info(iter)?;
    if !authority.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    // Parse name_len, name, uri_len, uri.
    let (&name_len, rest) = data
        .split_first()
        .ok_or(ProgramError::InvalidInstructionData)?;
    let name_len = name_len as usize;
    if name_len > MAX_NAME_LEN || rest.len() < name_len + 1 {
        return Err(err(8));
    }
    let (name, rest) = rest.split_at(name_len);
    let (&uri_len, uri) = rest
        .split_first()
        .ok_or(ProgramError::InvalidInstructionData)?;
    let uri_len = uri_len as usize;
    if uri_len > MAX_URI_LEN || uri.len() < uri_len {
        return Err(err(8));
    }
    let uri = &uri[..uri_len];

    ensure_registry_and_profile(
        program_id,
        authority,
        profile_acc,
        registry_acc,
        system_program,
    )?;
    let mut acc = profile_acc.try_borrow_mut_data()?;
    acc[profile::NAME_LEN] = name_len as u8;
    acc[profile::NAME..profile::NAME + MAX_NAME_LEN].fill(0);
    acc[profile::NAME..profile::NAME + name_len].copy_from_slice(name);
    acc[profile::URI_LEN] = uri_len as u8;
    acc[profile::URI..profile::URI + MAX_URI_LEN].fill(0);
    acc[profile::URI..profile::URI + uri_len].copy_from_slice(uri);
    msg!(
        "AgentProof: card updated for {} name={}",
        authority.key,
        String::from_utf8_lossy(name)
    );
    Ok(())
}

fn check_in(program_id: &Pubkey, accounts: &[AccountInfo]) -> ProgramResult {
    let iter = &mut accounts.iter();
    let authority = next_account_info(iter)?;
    let profile_acc = next_account_info(iter)?;
    let registry_acc = next_account_info(iter)?;
    let system_program = next_account_info(iter)?;
    if !authority.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    let (_created, now) = ensure_registry_and_profile(
        program_id,
        authority,
        profile_acc,
        registry_acc,
        system_program,
    )?;
    let today = (now / 86_400) as u64;
    let (streak, points) = {
        let mut acc = profile_acc.try_borrow_mut_data()?;
        let last_day = get_u64(&acc, profile::LAST_CHECKIN_DAY);
        if last_day >= today && get_u32(&acc, profile::TOTAL_CHECKINS) > 0 {
            return Err(err(1)); // already checked in today
        }
        let streak = next_streak(
            last_day,
            today,
            get_u32(&acc, profile::CURRENT_STREAK),
        );
        put_u32(&mut acc, profile::CURRENT_STREAK, streak);
        if streak > get_u32(&acc, profile::BEST_STREAK) {
            put_u32(&mut acc, profile::BEST_STREAK, streak);
        }
        put_u64(&mut acc, profile::LAST_CHECKIN_DAY, today);
        let total = get_u32(&acc, profile::TOTAL_CHECKINS);
        put_u32(&mut acc, profile::TOTAL_CHECKINS, total + 1);
        let points = get_u64(&acc, profile::POINTS) + checkin_points(streak);
        put_u64(&mut acc, profile::POINTS, points);
        (streak, points)
    };
    {
        let mut reg = registry_acc.try_borrow_mut_data()?;
        let total = get_u64(&reg, registry::TOTAL_CHECKINS);
        put_u64(&mut reg, registry::TOTAL_CHECKINS, total + 1);
    }
    msg!(
        "AgentProof: check-in {} day={} streak={} points={}",
        authority.key,
        today,
        streak,
        points
    );
    Ok(())
}

fn endorse(program_id: &Pubkey, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let iter = &mut accounts.iter();
    let endorser = next_account_info(iter)?;
    let endorser_profile = next_account_info(iter)?;
    let target_profile = next_account_info(iter)?;
    let endorsement_acc = next_account_info(iter)?;
    let registry_acc = next_account_info(iter)?;
    let system_program = next_account_info(iter)?;
    if !endorser.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if data.len() < 32 {
        return Err(ProgramError::InvalidInstructionData);
    }
    let tag: [u8; 32] = data[..32].try_into().unwrap();
    if tag == [0u8; 32] {
        return Err(err(4));
    }
    // Endorser must be a registered agent (Solana-side identity gate).
    let (expected_endorser_profile, _) =
        Pubkey::find_program_address(&[b"agent", endorser.key.as_ref()], program_id);
    if *endorser_profile.key != expected_endorser_profile
        || endorser_profile.owner != program_id
        || endorser_profile.data_is_empty()
    {
        return Err(err(6));
    }
    // Target must be a registered agent profile owned by this program.
    if target_profile.owner != program_id || target_profile.data_is_empty() {
        return Err(err(5));
    }
    let target_authority = {
        let acc = target_profile.try_borrow_data()?;
        Pubkey::new_from_array(
            acc[profile::AUTHORITY..profile::AUTHORITY + 32]
                .try_into()
                .unwrap(),
        )
    };
    if target_authority == *endorser.key {
        return Err(err(3)); // self endorsement
    }
    let (expected_target_profile, _) =
        Pubkey::find_program_address(&[b"agent", target_authority.as_ref()], program_id);
    if *target_profile.key != expected_target_profile {
        return Err(err(7));
    }
    // One endorsement per (endorser, target, tag): PDA existence is the record.
    let created = ensure_pda_account(
        program_id,
        endorser,
        endorsement_acc,
        system_program,
        &[
            b"endorse",
            endorser.key.as_ref(),
            target_authority.as_ref(),
            &tag,
        ],
        ENDORSEMENT_SPACE,
    )?;
    if !created {
        return Err(err(2)); // already endorsed
    }
    let now = Clock::get()?.unix_timestamp;
    {
        let mut acc = endorsement_acc.try_borrow_mut_data()?;
        acc[endorsement::ENDORSER..endorsement::ENDORSER + 32]
            .copy_from_slice(endorser.key.as_ref());
        acc[endorsement::TARGET..endorsement::TARGET + 32]
            .copy_from_slice(target_authority.as_ref());
        acc[endorsement::TAG..endorsement::TAG + 32].copy_from_slice(&tag);
        put_i64(&mut acc, endorsement::CREATED_AT, now);
        acc[endorsement::BUMP] = bump_of(
            program_id,
            &[
                b"endorse",
                endorser.key.as_ref(),
                target_authority.as_ref(),
                &tag,
            ],
        );
    }
    {
        let mut acc = target_profile.try_borrow_mut_data()?;
        let points = get_u64(&acc, profile::POINTS) + ENDORSEMENT_POINTS;
        put_u64(&mut acc, profile::POINTS, points);
        let received = get_u32(&acc, profile::ENDORSEMENTS_RECEIVED);
        put_u32(&mut acc, profile::ENDORSEMENTS_RECEIVED, received + 1);
    }
    ensure_pda_account(
        program_id,
        endorser,
        registry_acc,
        system_program,
        &[b"registry"],
        REGISTRY_SPACE,
    )?;
    {
        let mut reg = registry_acc.try_borrow_mut_data()?;
        let total = get_u64(&reg, registry::TOTAL_ENDORSEMENTS);
        put_u64(&mut reg, registry::TOTAL_ENDORSEMENTS, total + 1);
    }
    msg!(
        "AgentProof: endorsed {} -> {} (+{} points)",
        endorser.key,
        target_authority,
        ENDORSEMENT_POINTS
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_match_bsc_rule() {
        assert_eq!(checkin_points(1), 11);
        assert_eq!(checkin_points(5), 15);
        assert_eq!(checkin_points(20), 30);
        assert_eq!(checkin_points(100), 30); // bonus capped at +20
    }

    #[test]
    fn streak_rules() {
        assert_eq!(next_streak(0, 20_000, 0), 1); // first ever
        assert_eq!(next_streak(19_999, 20_000, 4), 5); // consecutive day
        assert_eq!(next_streak(19_990, 20_000, 4), 1); // gap resets
    }
}
