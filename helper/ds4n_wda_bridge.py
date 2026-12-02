# Copyright (c) 2026 Ds4n — Licensed under the MIT License. See ../LICENSE and ../NOTICE.md.
"""Zero-CLI WDA bridge helper for Ds4n iOS Keymapper.

Automatically discovers connected USB iPhone, finds an installed WebDriverAgentRunner
bundle, mounts DeveloperDiskImage if needed, establishes a no-root userspace tunnel
on iOS 17.4+/18/26+ (falling back to tunneld on iOS 17.0-17.3), and launches WDA.
"""

from __future__ import annotations

import argparse
import asyncio
import json
import sys
from typing import Any, Optional

from packaging.version import Version
from pymobiledevice3.exceptions import AlreadyMountedError, UserspaceTunnelUnavailableError
from pymobiledevice3.lockdown import create_using_usbmux
from pymobiledevice3.remote import userspace_tunnel
from pymobiledevice3.services.dvt.testmanaged.xcuitest import (
    TestConfig,
    XCUITestListener,
    XCUITestService,
)
from pymobiledevice3.services.installation_proxy import InstallationProxyService
from pymobiledevice3.services.mobile_image_mounter import auto_mount
from pymobiledevice3.tunneld.api import get_tunneld_devices


def emit(tag: str, msg: str = "") -> None:
    line = f"{tag}:{msg}" if msg else tag
    print(line, flush=True)


def pick_wda_bundles(apps: dict[str, dict[str, Any]]) -> list[dict[str, Any]]:
    candidates: list[dict[str, Any]] = []
    for bid, info in apps.items():
        low = (bid + " " + str(info.get("CFBundleDisplayName", ""))).lower()
        exe = str(info.get("CFBundleExecutable", ""))
        if ("webdriver" in low or "xctrunner" in low) and exe.endswith("-Runner"):
            ent = info.get("Entitlements") or {}
            get_task_allow = bool(ent.get("get-task-allow", False))
            candidates.append(
                {
                    "bundle_id": bid,
                    "display_name": info.get("CFBundleDisplayName", bid),
                    "executable": exe,
                    "signer": info.get("SignerIdentity", ""),
                    "get_task_allow": get_task_allow,
                    "dt_platform": info.get("DTPlatformVersion", ""),
                }
            )
    # Prefer Development-signed (get-task-allow=True) and newest platform version
    candidates.sort(
        key=lambda c: (
            1 if c["get_task_allow"] else 0,
            1 if "facebook" in c["bundle_id"].lower() else 0,
            c["dt_platform"],
        ),
        reverse=True,
    )
    return candidates


async def query_status(udid: Optional[str]) -> dict[str, Any]:
    lockdown = await create_using_usbmux(serial=udid, connection_type="USB")
    try:
        async with InstallationProxyService(lockdown=lockdown) as install_svc:
            apps = await install_svc.get_apps(application_type="User")
        wda_list = pick_wda_bundles(apps)
        return {
            "connected": True,
            "udid": lockdown.udid,
            "ios_version": lockdown.product_version,
            "device_name": lockdown.display_name,
            "wda_bundles": wda_list,
            "has_dev_wda": any(c["get_task_allow"] for c in wda_list),
            "error": None,
        }
    finally:
        await lockdown.close()


class BridgeListener(XCUITestListener):
    def __init__(self, bundle_id: str) -> None:
        self.bundle_id = bundle_id

    async def did_begin_executing_test_plan(self) -> None:
        emit("STATUS", f"WDA_PLAN_STARTED|{self.bundle_id}")

    async def test_case_did_start(self, test_class: str, method: str) -> None:
        emit("STATUS", f"WDA_RUNNING|{self.bundle_id}")

    async def did_fail_to_bootstrap(self, error: Exception) -> None:
        emit("STATUS", f"WDA_BOOTSTRAP_ERROR|{error}")

    async def initialization_for_ui_testing_did_fail(self, error: Exception) -> None:
        emit("STATUS", f"WDA_INIT_ERROR|{error}")


async def start_wda(udid: Optional[str], preferred_bundle_id: Optional[str]) -> int:
    emit("STATUS", "CONNECTING_USB")
    lockdown = await create_using_usbmux(serial=udid, connection_type="USB")
    target_udid = lockdown.udid
    ios_ver = lockdown.product_version
    major_ver = Version(ios_ver).major
    emit("INFO", f"Đã kết nối {lockdown.display_name} (iOS {ios_ver}, UDID {target_udid})")

    try:
        async with InstallationProxyService(lockdown=lockdown) as install_svc:
            apps = await install_svc.get_apps(application_type="User")
        candidates = pick_wda_bundles(apps)

        if preferred_bundle_id:
            bundle_id = preferred_bundle_id
            selected_info = next((c for c in candidates if c["bundle_id"] == bundle_id), None)
        elif candidates:
            selected_info = candidates[0]
            bundle_id = selected_info["bundle_id"]
        else:
            emit("STATUS", "NO_WDA_INSTALLED")
            return 2

        if selected_info and not selected_info.get("get_task_allow", False):
            emit(
                "WARN",
                f"WDA '{bundle_id}' đang ký không có get-task-allow=True ({selected_info.get('signer')}). Nếu timeout, hãy cài Ds4nWDA-Runner.ipa bằng Sideloadly (Apple ID).",
            )

        emit("STATUS", f"MOUNTING_DDI|{bundle_id}")
        try:
            await auto_mount(lockdown)
        except AlreadyMountedError:
            pass
        except Exception as mount_err:
            emit("WARN", f"DDI mount note: {mount_err}")
    finally:
        await lockdown.close()

    service_provider = None
    close_provider = False

    if major_ver >= 17:
        emit("STATUS", "CREATING_USERSPACE_TUNNEL")
        try:
            service_provider = await userspace_tunnel.establish_userspace_rsd(
                serial=target_udid,
                remotepairing_fallback=False,
            )
            close_provider = True
            emit("INFO", "Đã mở Userspace Tunnel (không cần quyền Admin).")
        except UserspaceTunnelUnavailableError:
            emit("WARN", "iOS 17.0-17.3 cần tunneld Admin — đang kiểm tra tunneld...")
            rsds = await get_tunneld_devices()
            service_provider = next((r for r in rsds if r.udid == target_udid), None)
            if service_provider is None:
                emit("STATUS", "NEED_ADMIN_TUNNELD")
                return 3
            close_provider = True
        except Exception as tun_err:
            emit("WARN", f"Userspace tunnel fallback ({tun_err}), thử tunneld...")
            try:
                rsds = await get_tunneld_devices()
                service_provider = next((r for r in rsds if r.udid == target_udid), None)
                close_provider = service_provider is not None
            except Exception:
                service_provider = None
            if service_provider is None:
                emit("STATUS", f"TUNNEL_ERROR|{tun_err}")
                return 3
    else:
        service_provider = await create_using_usbmux(serial=target_udid, connection_type="USB")
        close_provider = True

    try:
        emit("STATUS", f"LAUNCHING_WDA|{bundle_id}")
        cfg = await TestConfig.create_for(service_provider, bundle_id)
        svc = XCUITestService(service_provider)
        await svc.run(cfg, listener=BridgeListener(bundle_id))
        return 0
    except Exception as run_err:
        emit("STATUS", f"WDA_ERROR|{run_err}")
        return 4
    finally:
        if close_provider and service_provider is not None:
            try:
                await service_provider.close()
            except Exception:
                pass


def main() -> int:
    parser = argparse.ArgumentParser(description="Ds4n Zero-CLI WDA Bridge")
    parser.add_argument("--status-json", action="store_true", help="Print USB/WDA status as JSON")
    parser.add_argument("--start-wda", action="store_true", help="Auto-start WDA on connected iPhone")
    parser.add_argument("--udid", default=None, help="Optional target iPhone UDID")
    parser.add_argument("--bundle-id", default=None, help="Optional WDA bundle ID override")
    args = parser.parse_args()

    if args.status_json:
        try:
            data = asyncio.run(query_status(args.udid))
        except Exception as exc:
            data = {"connected": False, "wda_bundles": [], "has_dev_wda": False, "error": str(exc)}
        print(json.dumps(data, ensure_ascii=False))
        return 0 if data.get("connected") else 1

    if args.start_wda:
        try:
            return asyncio.run(start_wda(args.udid, args.bundle_id))
        except KeyboardInterrupt:
            return 0
        except Exception as exc:
            emit("STATUS", f"BRIDGE_ERROR|{exc}")
            return 1

    parser.print_help()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
