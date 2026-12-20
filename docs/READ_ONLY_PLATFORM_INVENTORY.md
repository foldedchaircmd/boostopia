# Read-only platform inventory

Boostopia's PC & Hardware page includes a supplementary, read-only inventory collected by the serialized worker. The inventory is advisory and does not change firmware, Windows security settings, drivers, disks or power configuration.

## Memory modules

The local PowerShell/CIM query reads `Win32_PhysicalMemory` fields for device locator, manufacturer, part number, capacity, configured clock speed, SMBIOS memory type, form factor and rank.

- `ConfiguredClockSpeed` is reported in MHz. The separate legacy `Speed` field is a latency in nanoseconds, so Boostopia deliberately does not use it as a fallback clock value.
- Module capacity is reported from firmware data; Windows' physical memory total remains the authoritative machine-level RAM reading.
- Device locator strings are not used to infer memory channels. Slot labels and incomplete firmware tables do not prove single/dual/quad channel topology.
- Serial numbers are not queried.
- Unknown or zero firmware values are shown as unavailable, not as measured zero.

Reference: https://learn.microsoft.com/windows/win32/cimwin32prov/win32-physicalmemory

## Platform security facts

The page shows only the facts returned by Windows:
- Secure Boot's Windows-reported state, when the registry state is available.
- TPM presence, current enablement/activation where the TPM provider methods successfully report them, reported specification version and firmware revision from the local TPM CIM provider. The query uses the live `IsEnabled` and `IsActivated` methods rather than the `IsEnabled_InitialValue` / `IsActivated_InitialValue` snapshots.
- VBS status from `Win32_DeviceGuard.VirtualizationBasedSecurityStatus` (0 = not enabled, 1 = enabled but not running, 2 = enabled and running).
- Memory Integrity/HVCI status from the Device Guard running/configured service lists.

The Device Guard service-list code 2 means Memory Integrity is running. This is independent from a universal game compatibility verdict. Different games and anti-cheat providers can require different conditions. Boostopia does not say that a PC is "anti-cheat compatible" based on these fields, and it never advises disabling security protections to improve performance.

If a provider is unavailable, access is denied, the system is using a non-UEFI configuration, or a property is not exposed, the UI shows unknown/unavailable. It does not convert missing data into Disabled.

References:
- https://learn.microsoft.com/en-us/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity
- https://learn.microsoft.com/en-us/powershell/module/secureboot/confirm-securebootuefi

## Physical disk status

Where the Windows Storage Management provider exposes `Get-PhysicalDisk`, Boostopia reads HealthStatus, OperationalStatus, MediaType and capacity. It does not query serial number or unique disk identifiers. It does not infer disk failure when the provider is absent or returns no devices.

This is a provider-level health summary, not a complete SMART diagnostic or a prediction of remaining life. Boostopia does not display disk temperature or wear values in this feature. Logical-volume free space and per-session logical-disk latency remain separate measurements; a physical device is not automatically mapped to a game volume.

Reference: https://learn.microsoft.com/en-us/powershell/module/storage/get-physicaldisk

## Firmware and system model

The page reads BIOS manufacturer, SMBIOS BIOS version and release date, plus system manufacturer/model from local CIM classes. These fields are descriptive only. Boostopia does not scan for or install BIOS/firmware updates.

## Execution and privacy

- PowerShell is invoked without a visible console from the serialized worker, not the UI thread. The inventory process has a 15-second hard timeout; timeout or provider failure leaves inventory facts unavailable and the worker continues. The inventory process has a bounded timeout; timeout or provider failure leaves inventory facts unavailable and the worker continues.
- The script is a fixed, read-only inventory query; it does not execute user input.
- No serial numbers, disk unique IDs or TPM ownership secrets are collected.
- No network request or telemetry upload is performed.
- Query failures leave facts unavailable; they do not produce a green/healthy status.

## Validation still required

The CI build only proves target compilation and package creation. On Windows, verify the inventory on at least:
1. UEFI + TPM 2.0 device with Secure Boot and Memory Integrity on.
2. UEFI device with Secure Boot off and/or TPM provider unavailable.
3. BIOS/legacy or virtual machine where one or more hardware providers are not exposed.
4. System with no Storage Management provider results.

Check that missing fields stay unknown, the UI remains responsive during refresh, and PowerShell failures/timeouts do not block the rest of PC & Hardware data.
