//! Pure parsing and display policy for read-only local hardware/security inventory.
//! Missing CIM/provider values stay unknown; this module never infers hardware topology.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryModule {
    pub locator: String,
    pub manufacturer: String,
    pub part_number: String,
    pub capacity_bytes: Option<u64>,
    pub configured_mhz: Option<u32>,
    pub smbios_type: Option<u32>,
    pub form_factor: Option<u32>,
    pub rank: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SecurityFacts {
    pub secure_boot: Option<bool>,
    pub tpm_present: Option<bool>,
    pub tpm_enabled: Option<bool>,
    pub tpm_activated: Option<bool>,
    pub tpm_version: String,
    pub tpm_manufacturer_version: String,
    /// Win32_DeviceGuard.VirtualizationBasedSecurityStatus: 0 disabled, 1 configured/not running, 2 running.
    pub vbs_status: Option<u32>,
    pub security_services_configured: Vec<u32>,
    pub security_services_running: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PhysicalDisk {
    pub health: String,
    pub operational: String,
    pub media_type: String,
    pub friendly_name: String,
    pub size_bytes: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FirmwareFacts {
    pub bios_vendor: String,
    pub bios_version: String,
    pub bios_date: String,
    pub system_manufacturer: String,
    pub system_model: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlatformInventory {
    pub memory_modules: Vec<MemoryModule>,
    pub security: SecurityFacts,
    pub physical_disks: Vec<PhysicalDisk>,
    pub firmware: FirmwareFacts,
}

fn bool_value(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}
fn number<T: std::str::FromStr>(value: &str) -> Option<T> { value.trim().parse().ok() }
fn number_if_nonzero<T: std::str::FromStr + PartialEq + Default>(value: &str) -> Option<T> {
    number::<T>(value).filter(|v| *v != T::default())
}
fn number_list(value: &str) -> Vec<u32> {
    value.split(',').filter_map(|x| number::<u32>(x)).collect()
}

/// Parses the fixed pipe-delimited rows emitted by Boostopia's constant, read-only
/// PowerShell/CIM inventory script. This parser is platform-independent and tested.
pub fn parse_cim_output(output: &str) -> PlatformInventory {
    let mut inventory = PlatformInventory::default();
    for line in output.lines() {
        let fields: Vec<&str> = line.trim().split('|').collect();
        match fields.first().copied().unwrap_or("") {
            "MEM" if fields.len() >= 9 => inventory.memory_modules.push(MemoryModule {
                locator: fields[1].to_string(),
                manufacturer: fields[2].to_string(),
                part_number: fields[3].to_string(),
                capacity_bytes: number_if_nonzero(fields[4]),
                // Win32_PhysicalMemory.ConfiguredClockSpeed is MHz. The separate
                // Speed property is a latency in ns and is intentionally not parsed.
                configured_mhz: number_if_nonzero(fields[5]),
                smbios_type: number_if_nonzero(fields[6]),
                form_factor: number_if_nonzero(fields[7]),
                rank: number_if_nonzero(fields[8]),
            }),
            "GUARD" if fields.len() >= 4 => {
                inventory.security.vbs_status = number::<u32>(fields[1]).filter(|v| *v <= 2);
                inventory.security.security_services_configured = number_list(fields[2]);
                inventory.security.security_services_running = number_list(fields[3]);
            }
            "SECUREBOOT" if fields.len() >= 2 => inventory.security.secure_boot = bool_value(fields[1]),
            "TPM" if fields.len() >= 6 => {
                inventory.security.tpm_present = bool_value(fields[1]);
                inventory.security.tpm_enabled = bool_value(fields[2]);
                inventory.security.tpm_activated = bool_value(fields[3]);
                inventory.security.tpm_version = fields[4].to_string();
                inventory.security.tpm_manufacturer_version = fields[5].to_string();
            }
            "DISK" if fields.len() >= 6 => inventory.physical_disks.push(PhysicalDisk {
                health: fields[1].to_string(),
                operational: fields[2].to_string(),
                media_type: fields[3].to_string(),
                size_bytes: number_if_nonzero(fields[4]),
                friendly_name: fields[5].to_string(),
            }),
            "BIOS" if fields.len() >= 4 => {
                inventory.firmware.bios_vendor = fields[1].to_string();
                inventory.firmware.bios_version = fields[2].to_string();
                inventory.firmware.bios_date = fields[3].to_string();
            }
            "SYSTEM" if fields.len() >= 3 => {
                inventory.firmware.system_manufacturer = fields[1].to_string();
                inventory.firmware.system_model = fields[2].to_string();
            }
            _ => {}
        }
    }
    inventory
}

pub fn memory_type_name(value: Option<u32>) -> &'static str {
    match value {
        Some(20) => "DDR",
        Some(21) => "DDR2",
        Some(22) => "DDR2 FB-DIMM",
        Some(24) => "DDR3",
        Some(26) => "DDR4",
        Some(27) => "LPDDR",
        Some(28) => "LPDDR2",
        Some(29) => "LPDDR3",
        Some(30) => "LPDDR4",
        Some(32) => "HBM",
        Some(33) => "HBM2",
        Some(34) => "DDR5",
        Some(35) => "LPDDR5",
        Some(0) | None => "Type not reported",
        Some(_) => "Other / firmware code",
    }
}
pub fn memory_form_name(value: Option<u32>) -> &'static str {
    match value {
        Some(1) => "Other",
        Some(2) => "SiP",
        Some(3) => "DIP",
        Some(4) => "ZIP",
        Some(5) => "SOJ",
        Some(6) => "Proprietary",
        Some(7) => "SIMM",
        Some(8) => "DIMM",
        Some(9) => "TSOP",
        Some(10) => "PGA",
        Some(11) => "RIMM",
        Some(12) => "SO-DIMM",
        Some(13) => "SRIMM",
        Some(14) => "SMD",
        Some(15) => "SSMP",
        Some(16) => "QFP",
        Some(17) => "TQFP",
        Some(18) => "SOIC",
        Some(19) => "LCC",
        Some(20) => "PLCC",
        Some(21) => "FPGA",
        Some(22) => "LGA",
        Some(0) | None => "Form factor not reported",
        Some(_) => "Other / firmware code",
    }
}
pub fn yes_no_unknown(value: Option<bool>) -> &'static str {
    match value { Some(true) => "Yes", Some(false) => "No", None => "Unknown / unavailable" }
}
pub fn vbs_state(value: Option<u32>) -> &'static str {
    match value { Some(0) => "Disabled", Some(1) => "Configured, not running", Some(2) => "Running", _ => "Unknown / unavailable" }
}
pub fn memory_integrity_state(security: &SecurityFacts) -> &'static str {
    if security.security_services_running.contains(&2) { "Running" }
    else if security.security_services_configured.contains(&2) { "Configured, not running" }
    else if security.vbs_status == Some(0) { "Not configured / off" }
    else { "Not reported" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_complete_inventory_rows() {
        let rows = concat!(
            "MEM|DIMM_A1|Vendor|PART-1|17179869184|5600|34|8|2\n",
            "GUARD|2|1,2|2,3\n",
            "SECUREBOOT|1\n",
            "TPM|1|true|true|2.0|7.2.1\n",
            "DISK|Healthy|OK|SSD|1000204886016|NVMe Example Model\n",
            "BIOS|Example BIOS|1.23.4|2026-01-02\n",
            "SYSTEM|Example Vendor|Example Model\n"
        );
        let data = parse_cim_output(rows);
        assert_eq!(data.memory_modules.len(), 1);
        assert_eq!(data.memory_modules[0].capacity_bytes, Some(17179869184));
        assert_eq!(data.memory_modules[0].configured_mhz, Some(5600));
        assert_eq!(data.memory_modules[0].smbios_type, Some(34));
        assert_eq!(data.memory_modules[0].rank, Some(2));
        assert_eq!(data.security.secure_boot, Some(true));
        assert_eq!(data.security.tpm_present, Some(true));
        assert_eq!(data.security.vbs_status, Some(2));
        assert!(data.security.security_services_running.contains(&2));
        assert_eq!(data.physical_disks[0].health, "Healthy");
        assert_eq!(data.physical_disks[0].friendly_name, "NVMe Example Model");
        assert_eq!(data.firmware.bios_version, "1.23.4");
        assert_eq!(data.firmware.system_model, "Example Model");
    }

    #[test]
    fn missing_and_zero_fields_remain_unknown() {
        let data = parse_cim_output("MEM|Slot A|||0|0|0|0|0\nGUARD|9|||\nSECUREBOOT|unknown\nDISK|Unknown|||0|\n");
        let module = &data.memory_modules[0];
        assert_eq!(module.capacity_bytes, None);
        assert_eq!(module.configured_mhz, None);
        assert_eq!(module.smbios_type, None);
        assert_eq!(data.security.vbs_status, None);
        assert_eq!(data.security.secure_boot, None);
        assert_eq!(data.physical_disks[0].size_bytes, None);
        assert_eq!(data.security.tpm_present, None);
    }

    #[test]
    fn memory_integrity_requires_the_explicit_service_code() {
        let mut security = SecurityFacts { vbs_status: Some(2), ..Default::default() };
        assert_eq!(memory_integrity_state(&security), "Not reported");
        security.security_services_configured.push(2);
        assert_eq!(memory_integrity_state(&security), "Configured, not running");
        security.security_services_running.push(2);
        assert_eq!(memory_integrity_state(&security), "Running");
    }

    #[test]
    fn firmware_codes_are_not_overinterpreted() {
        assert_eq!(memory_type_name(Some(34)), "DDR5");
        assert_eq!(memory_type_name(Some(999)), "Other / firmware code");
        assert_eq!(memory_form_name(Some(12)), "SO-DIMM");
        assert_eq!(memory_form_name(Some(14)), "SMD");
        assert_eq!(memory_form_name(Some(8)), "DIMM");
        assert_eq!(vbs_state(Some(1)), "Configured, not running");
        assert_eq!(yes_no_unknown(None), "Unknown / unavailable");
    }
}
