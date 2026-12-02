// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See ../../LICENSE and ../../NOTICE.md.

import SwiftUI
import UIKit

struct ContentView: View {
    @State private var selectedTab = 0
    @State private var devModeChecked = false
    @State private var wdaChecked = false
    @State private var usbTrusted = false

    var body: some View {
        NavigationView {
            TabView(selection: $selectedTab) {
                SetupChecklistTab(
                    devModeChecked: $devModeChecked,
                    wdaChecked: $wdaChecked,
                    usbTrusted: $usbTrusted
                )
                .tabItem {
                    Label("Kết Nối & View Màn", systemImage: "iphone.radiowaves.left.and.right")
                }
                .tag(0)

                SideloadGuideTab()
                .tabItem {
                    Label("Hướng Dẫn Map Phím", systemImage: "keyboard")
                }
                .tag(1)

                LicenseTab()
                .tabItem {
                    Label("Bản Quyền Ds4n", systemImage: "doc.text")
                }
                .tag(2)
            }
            .navigationTitle("Ds4n Companion")
        }
        .navigationViewStyle(.stack)
    }
}

struct SetupChecklistTab: View {
    @Binding var devModeChecked: Bool
    @Binding var wdaChecked: Bool
    @Binding var usbTrusted: Bool
    @State private var wdaProbeStatus: String = "Chưa kiểm tra cổng 8100 & 9100 trên máy"
    @State private var probingWda = false

    var allReady: Bool {
        devModeChecked && wdaChecked && usbTrusted
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                HStack(spacing: 14) {
                    Image("Ds4nLogo")
                        .resizable()
                        .scaledToFill()
                        .frame(width: 56, height: 56)
                        .clipShape(RoundedRectangle(cornerRadius: 12))

                    VStack(alignment: .leading, spacing: 4) {
                        Text("Ds4n Companion v1.1.1")
                            .font(.headline)
                            .foregroundColor(.cyan)
                        Text("Kết nối tự động Zero-CLI • View Màn & Map Phím\nTác giả: Ds4n • MIT License")
                            .font(.caption)
                            .foregroundColor(.secondary)
                    }
                }
                .padding()
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Color(.secondarySystemBackground))
                .cornerRadius(12)

                VStack(alignment: .leading, spacing: 10) {
                    Text("1. Thiết Lập 1 Lần Trên iPhone")
                        .font(.subheadline).bold()
                    Toggle("Đã bật Chế độ nhà phát triển (Developer Mode)", isOn: $devModeChecked)
                    Toggle("Đã cài Ds4nWDA-Runner.ipa bằng Sideloadly", isOn: $wdaChecked)
                    Toggle("Đã cắm cáp USB & bấm 'Tin cậy máy tính này'", isOn: $usbTrusted)

                    HStack {
                        Image(systemName: allReady ? "checkmark.shield.fill" : "lock.shield")
                            .foregroundColor(allReady ? .green : .orange)
                        Text(
                            allReady
                                ? "Sẵn sàng! Mở Ds4n iOS Keymapper trên PC — app sẽ tự bật WDA không cần gõ lệnh."
                                : "Hoàn tất 3 bước trên rồi cắm cáp mở app Ds4n trên PC."
                        )
                        .font(.footnote)
                    }
                    .padding(.top, 4)

                    Button(action: openAppSettings) {
                        Label("Mở Cài Đặt iPhone", systemImage: "gearshape")
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.bordered)
                }
                .padding()
                .background(Color(.secondarySystemBackground))
                .cornerRadius(12)

                VStack(alignment: .leading, spacing: 10) {
                    Text("2. Kiểm Tra Trạng Thái Ds4n WDA (8100 & 9100)")
                        .font(.subheadline).bold()
                    Text(wdaProbeStatus)
                        .font(.caption)
                        .foregroundColor(.secondary)
                    Button(action: checkLocalWda) {
                        HStack {
                            Image(systemName: "antenna.radiowaves.left.and.right")
                            Text(probingWda ? "Đang kiểm tra..." : "Kiểm Tra WDA & Luồng Màn Hình")
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 8)
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(probingWda)
                }
                .padding()
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Color(.secondarySystemBackground))
                .cornerRadius(12)
            }
            .padding()
        }
    }

    private func openAppSettings() {
        if let url = URL(string: UIApplication.openSettingsURLString) {
            UIApplication.shared.open(url)
        }
    }

    private func checkLocalWda() {
        probingWda = true
        wdaProbeStatus = "Đang kiểm tra http://127.0.0.1:8100/status..."
        guard let url = URL(string: "http://127.0.0.1:8100/status") else { return }
        var req = URLRequest(url: url)
        req.timeoutInterval = 2.0
        URLSession.shared.dataTask(with: req) { _, resp, err in
            DispatchQueue.main.async {
                probingWda = false
                if let http = resp as? HTTPURLResponse, http.statusCode == 200 {
                    wdaChecked = true
                    wdaProbeStatus = "WDA đang chạy (HTTP 200)! Bạn đã sẵn sàng mở View Màn trên PC."
                } else {
                    wdaProbeStatus = "WDA chưa bật (\(err?.localizedDescription ?? "cổng 8100 chưa mở")). Chỉ cần cắm cáp và mở Ds4n iOS Keymapper trên PC để app tự khởi chạy WDA."
                }
            }
        }.resume()
    }
}

struct SideloadGuideTab: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                GuideCard(
                    title: "Tại sao có 2 file IPA: Ds4nWDA-Runner & Ds4nCompanion?",
                    bodyText: "Apple quy định chỉ ứng dụng dạng XCTestRunner ('Ds4n WDA') mới được phép gửi cú chạm vào game khác qua USB, còn ứng dụng thường ('Ds4n Companion') hiển thị giao diện hướng dẫn và kiểm tra kết nối. Từ bản v1.1.0, cả 2 đều đóng gói sẵn mang logo Ds4n trong mục GitHub Releases."
                )
                GuideCard(
                    title: "Cài 1 lần trên iPhone bằng Sideloadly",
                    bodyText: "1. Tải Ds4nWDA-Runner.ipa (và Ds4nCompanion.ipa) từ GitHub Releases của Ds4n.\n2. Kéo thả vào Sideloadly -> đăng nhập Apple ID cá nhân (hoặc cert Development có get-task-allow=true) -> Start.\n3. Vào Cài đặt > Cài đặt chung > Quản lý VPN & Thiết bị -> Tin cậy, và BẬT Developer Mode."
                )
                GuideCard(
                    title: "Chơi game trên Windows — Không cần gõ bất kỳ lệnh nào!",
                    bodyText: "1. Giải nén file ds4n-ios-keymapper-windows-portable.zip.\n2. Cắm cáp USB vào PC -> bấm Tin cậy.\n3. Mở ds4n-ios-keymapper.exe -> App tự mở USB Forward & tự kích hoạt WDA trên iPhone -> Nhấn Mở khóa View Màn & nhấn F1 để khóa chuột chơi!"
                )
            }
            .padding()
        }
    }
}

struct LicenseTab: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                HStack(spacing: 12) {
                    Image("Ds4nLogo")
                        .resizable()
                        .scaledToFill()
                        .frame(width: 44, height: 44)
                        .clipShape(RoundedRectangle(cornerRadius: 10))
                    VStack(alignment: .leading) {
                        Text("MIT License — Copyright (c) 2026 Ds4n")
                            .font(.headline)
                            .foregroundColor(.cyan)
                        Text("Phiên bản 1.1.1")
                            .font(.caption)
                            .foregroundColor(.secondary)
                    }
                }
                Text("Mã nguồn mở hoàn toàn miễn phí cho sử dụng cá nhân và cộng đồng. Mọi bản sửa đổi hoặc phân phối lại phải giữ nguyên thông báo bản quyền của Ds4n.")
                    .font(.footnote)
                    .foregroundColor(.secondary)
            }
            .padding()
        }
    }
}

struct GuideCard: View {
    let title: String
    let bodyText: String

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title).font(.subheadline).bold().foregroundColor(.cyan)
            Text(bodyText).font(.footnote).foregroundColor(.primary)
        }
        .padding()
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color(.secondarySystemBackground))
        .cornerRadius(12)
    }
}
