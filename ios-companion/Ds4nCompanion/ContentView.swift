// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See ../../LICENSE and ../../NOTICE.md.

import ReplayKit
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
    }
}

struct SetupChecklistTab: View {
    @Binding var devModeChecked: Bool
    @Binding var wdaChecked: Bool
    @Binding var usbTrusted: Bool

    var allReady: Bool {
        devModeChecked && wdaChecked && usbTrusted
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                VStack(alignment: .leading, spacing: 6) {
                    Text("Ds4n Companion — Hỗ trợ View Màn & Map Phím")
                        .font(.headline)
                        .foregroundColor(.cyan)
                    Text("Cài bằng Sideloadly • Phiên bản 1.0.0 • Tác giả: Ds4n")
                        .font(.caption)
                        .foregroundColor(.secondary)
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
                    Text("2. Phát Màn Hình Qua ReplayKit (Tùy chọn)")
                        .font(.subheadline).bold()
                    Text("Nhấn nút bên dưới để kích hoạt Ds4nBroadcastExtension truyền khung hình màn hình iPhone.")
                        .font(.caption)
                        .foregroundColor(.secondary)
                    BroadcastPickerRepresentable()
                        .frame(width: 56, height: 56)
                }
                .padding()
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Color(.secondarySystemBackground))
                .cornerRadius(12)
            }
            .padding()
        }
    }
}

struct SideloadGuideTab: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                GuideCard(
                    title: "Tại sao cần cả Ds4n Companion & WebDriverAgent?",
                    bodyText: "Trên iOS chưa jailbreak, Apple không cho phép một app thông thường tự tạo cú chạm vào game khác. Do đó WebDriverAgent (cài qua Sideloadly) đảm nhận nhận phím/chuột từ PC và phát luồng màn hình MJPEG (cổng 8100 & 9100), còn Ds4n Companion giúp kiểm tra checklist & ReplayKit."
                )
                GuideCard(
                    title: "Cách cài IPA bằng Sideloadly",
                    bodyText: "1. Tải Sideloadly trên Windows (sideloadly.io).\n2. Cắm iPhone qua cáp USB.\n3. Kéo file WebDriverAgent.ipa và Ds4nCompanion.ipa vào Sideloadly.\n4. Nhập Apple ID phụ -> Bấm Start.\n5. Vào Cài đặt > Cài đặt chung > Quản lý VPN & Thiết bị -> Tin cậy."
                )
                GuideCard(
                    title: "Cách dùng trên Windows (Ds4n iOS Keymapper)",
                    bodyText: "1. Mở Ds4n iOS Keymapper trên PC.\n2. Xác nhận đủ các mục ở Setup Gate.\n3. Bấm 'Mở khóa View Màn & Map Phím'.\n4. Kéo thả nút WASD, Chuột Xoay Tâm, Phím Chiêu đúng vị trí game -> Bấm F1 để bắt đầu chơi!"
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
                Text("MIT License — Copyright (c) 2026 Ds4n")
                    .font(.headline)
                    .foregroundColor(.cyan)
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

struct BroadcastPickerRepresentable: UIViewRepresentable {
    func makeUIView(context: Context) -> RPSystemBroadcastPickerView {
        let picker = RPSystemBroadcastPickerView(frame: CGRect(x: 0, y: 0, width: 56, height: 56))
        picker.preferredExtension = "com.ds4n.companion.broadcast"
        picker.showsMicrophoneButton = false
        return picker
    }

    func updateUIView(_ uiView: RPSystemBroadcastPickerView, context: Context) {}
}
