// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See ../../LICENSE and ../../NOTICE.md.

import SwiftUI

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
    @State private var wdaProbeStatus: String = "Chưa kiểm tra cổng 8100 trên máy"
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
                        Text("Ds4n Companion v1.0.1")
                            .font(.headline)
                            .foregroundColor(.cyan)
                        Text("Hỗ trợ View Màn & Map Phím PC-to-iOS\nTác giả: Ds4n • MIT License")
                            .font(.caption)
                            .foregroundColor(.secondary)
                    }
                }
                .padding()
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Color(.secondarySystemBackground))
                .cornerRadius(12)

                VStack(alignment: .leading, spacing: 10) {
                    Text("1. Kiểm Tra Điều Kiện Trên iPhone")
                        .font(.subheadline).bold()
                    Toggle("Đã bật Chế độ nhà phát triển (Developer Mode)", isOn: $devModeChecked)
                    Toggle("Đã cài & tin cậy WebDriverAgent (Sideloadly)", isOn: $wdaChecked)
                    Toggle("Đã cắm cáp USB & bấm 'Tin cậy máy tính này'", isOn: $usbTrusted)

                    HStack {
                        Image(systemName: allReady ? "checkmark.shield.fill" : "lock.shield")
                            .foregroundColor(allReady ? .green : .orange)
                        Text(
                            allReady
                                ? "Sẵn sàng! Mở WebDriverAgent rồi vào app Ds4n trên PC."
                                : "Hãy hoàn tất 3 bước trên trước khi View Màn trên PC."
                        )
                        .font(.footnote)
                    }
                    .padding(.top, 4)
                }
                .padding()
                .background(Color(.secondarySystemBackground))
                .cornerRadius(12)

                VStack(alignment: .leading, spacing: 10) {
                    Text("2. Kiểm Tra WebDriverAgent (Port 8100)")
                        .font(.subheadline).bold()
                    Text(wdaProbeStatus)
                        .font(.caption)
                        .foregroundColor(.secondary)
                    Button(action: checkLocalWda) {
                        HStack {
                            Image(systemName: "antenna.radiowaves.left.and.right")
                            Text(probingWda ? "Đang kiểm tra..." : "Kiểm Tra WDA Trên iPhone")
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

    private func checkLocalWda() {
        probingWda = true
        wdaProbeStatus = "Đang thử kết nối http://127.0.0.1:8100/status..."
        guard let url = URL(string: "http://127.0.0.1:8100/status") else { return }
        var req = URLRequest(url: url)
        req.timeoutInterval = 2.0
        URLSession.shared.dataTask(with: req) { _, resp, err in
            DispatchQueue.main.async {
                probingWda = false
                if let http = resp as? HTTPURLResponse, http.statusCode == 200 {
                    wdaChecked = true
                    wdaProbeStatus = "WDA đang chạy (HTTP 200)! Cắm cáp USB và mở Ds4n trên PC."
                } else {
                    wdaProbeStatus = "Chưa thấy WDA ở cổng 8100 (\(err?.localizedDescription ?? "chưa chạy"))."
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
                    title: "Cơ chế View Màn & Map Phím PC-to-iOS",
                    bodyText: "Trên iOS chưa jailbreak, Apple khóa sandbox giữa các ứng dụng. Vì vậy để PC xem màn hình và điều khiển chạm vào game, hệ thống dùng WebDriverAgent (cài bằng Sideloadly / chứng chỉ UDID) mở cổng 8100 (touch) & 9100 (MJPEG) qua cáp USB."
                )
                GuideCard(
                    title: "Cài IPA ổn định bằng Sideloadly / Chứng chỉ UDID",
                    bodyText: "1. Với Sideloadly: Kéo thả Ds4nCompanion-unsigned.ipa và WebDriverAgent.ipa -> nhập Apple ID -> Start.\n2. Nếu dùng chứng chỉ thương mại (.p12 + .mobileprovision): ưu tiên chứng chỉ Development theo UDID máy để WDA chạy ổn định 1 năm không bị thu hồi sau 7 ngày.\n3. Vào Cài đặt > Cài đặt chung > Quản lý VPN & Thiết bị -> Tin cậy chứng chỉ, và BẬT Developer Mode."
                )
                GuideCard(
                    title: "Kết nối với Ds4n iOS Keymapper trên Windows",
                    bodyText: "1. Cắm cáp USB vào PC -> bấm Tin cậy.\n2. Mở Ds4n iOS Keymapper trên Windows -> nhấn 'Bật USB Forward (18100 & 19100)' -> Quét lại.\n3. Khi hiện Sẵn sàng -> bấm Mở Khóa View Màn & nhấn F1 để chơi!"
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
                        Text("Phiên bản 1.0.1")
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
