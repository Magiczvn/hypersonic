# Thuật toán & chiến thuật bot Hypersonic

Code: `src/*.rs` (Rust). CodinGame chỉ nhận 1 file → `scripts/bundle-rust.py` gộp thành `submission/hypersonic-bot.rs`.
League hiện tại: **Wood 2** (lên từ Wood 3 ngày 2026-11-24, hạng 1/457 Wood 3).

| Submission | Ngày | Thuật toán |
|---|---|---|
| 41801444 | 2026-11-24 | Python, tham lam 1 bước |
| 41801457 | 2026-11-24 | Rust, tham lam 1 bước → #1 Wood 3, thăng hạng |
| 41801675 | 2026-11-24 | Rust, Smitsimax + mô phỏng luật Wood 2 (vật phẩm) |

## 1. Luật đang áp dụng (Wood 2)

- Lưới 13×11. `.` sàn, chữ số = hộp (`0` rỗng, `1` chứa vật phẩm tăng tầm, `2` chứa vật phẩm thêm bom).
- 2 người chơi, hành động **đồng thời**. Chưa có sát thương.
- Bom nổ sau 8 lượt, tầm nổ `range` (ban đầu 3), nổ dây chuyền.
- Vật phẩm: `1` = +1 tầm nổ (cho bom đặt sau), `2` = +1 bom mang được.
- Thắng = phá nhiều hộp hơn sau 200 lượt. 100 ms/lượt (lượt đầu 1000 ms).

## 2. Kiến trúc

| File | Vai trò |
|---|---|
| `game.rs` | Bộ mô phỏng luật chính xác (`explode()` + `act()`) |
| `game_tests.rs` | 12 unit test cho luật |
| `turn_input.rs` | Đọc stdin → `State` |
| `search.rs` | Smitsimax (MCTS tách đôi) |
| `heuristic.rs` | Tiềm năng vị trí ở lá (thuật toán tham lam cũ) |
| `sync_check.rs` | So mô phỏng với game thật + đo độ chính xác dự đoán đối thủ (stderr) |
| `main.rs` | Vòng lặp, quản lý thời gian, in lệnh |

## 3. Bộ mô phỏng — nền tảng của mọi thuật toán tìm kiếm

Search chỉ tốt khi mô phỏng **giống hệt** server. Mỗi lượt chia 2 pha để chọn nước đi hợp lệ chính xác:

1. `explode()`: mọi bom −1; bom về 0 nổ ngay, nổ dây chuyền. Tia nổ = ô tâm + `range−1` ô mỗi hướng, dừng ở (và tính cả) hộp / vật phẩm / bom. Hộp trúng: +1 điểm cho **mỗi** chủ của vụ nổ trúng nó. Vật phẩm trên sàn trúng nổ bị phá.
2. `act()`: đặt bom (nếu còn bom và ô chưa có bom) → di chuyển → nhặt vật phẩm → hộp bị phá biến mất, lộ vật phẩm bên trong → bom đã nổ rời bản đồ và trả lại cho chủ → bom mới xuất hiện (timer 8).

### Các chi tiết luật tìm ra nhờ đối chiếu với game thật (statement không nói rõ)

Mỗi lượt, `sync_check` lấy trạng thái lượt trước + nước đi của mình + nước đi suy ra của đối thủ, chạy mô phỏng và so với input thật. Lệch → in `DESYNC` ra stderr. Nhờ vậy tìm ra:

- **Tầm nổ 3 = ô tâm + 2 ô mỗi hướng** (đã kiểm chứng).
- **Hộp đã nổ vẫn chặn đường trong lượt đó**, vật phẩm bên trong chỉ xuất hiện cuối lượt.
- **Bom nổ chỉ được trả lại vào cuối lượt** → không thể đặt bom mới trong lượt bom cũ vừa nổ. (Server ghi *"wants to place a bomb but cannot"*.)
- **Bom vừa nổ vẫn chiếm ô tới cuối lượt** → không đặt bom mới ngay ô đó trong cùng lượt.

Kết quả: **0 desync** trên 3 trận test liên tiếp.

## 4. Thuật toán tìm kiếm: Smitsimax (MCTS tách đôi cho nước đi đồng thời)

### Vì sao không dùng alpha-beta / minimax
- Hypersonic đi **đồng thời**. Alpha-beta bắt phải giả định đối thủ đi sau và thấy nước của mình (paranoid) → đánh giá quá bi quan.
- Bom cần 8 lượt mới nổ. Với ~10 nước mỗi bên (100 cặp/lượt), alpha-beta trong 100 ms chỉ sâu ~3 lượt → **không thấy được kết quả của chính quả bom vừa đặt**.

### Smitsimax hoạt động thế nào
- Mỗi người chơi có **cây riêng**, chỉ chứa nước đi của chính họ. Nước đi = hướng (đứng / phải / trái / xuống / lên) × có đặt bom hay không → 10 ô hành động.
- Mỗi vòng lặp (`iterate`), từ trạng thái hiện tại, lặp 14 lượt:
  1. `explode()`, rồi mỗi người chọn nước **trong cây của mình** bằng UCB1 (chỉ xét nước hợp lệ ở trạng thái mô phỏng hiện tại). Ra khỏi cây → chọn ngẫu nhiên (rollout).
  2. Mô phỏng nước đi chung của cả hai bằng `act()`.
  3. Mỗi cây mở rộng tối đa 1 nút mới mỗi vòng lặp.
- Sau 14 lượt: cho các bom còn đang đếm nổ hết để tính điểm của chúng.
- **Phần thưởng** (góc nhìn người chơi 0, có chiết khấu γ = 0.95 mỗi lượt):
  - `(hộp mình phá − hộp đối thủ phá)`
  - `+ 0.6 × (vật phẩm mình nhặt − vật phẩm đối thủ nhặt)`
  - `+ 0.5 × (tiềm năng vị trí mình − của đối thủ)` ở lá: tiềm năng = max `hộp/(khoảng cách+2)` (chính là bot tham lam cũ).
- Lan truyền ngược: cây người chơi 0 cộng `+r`, cây người chơi 1 cộng `−r` (tổng bằng 0). Mỗi bên đều cố tối đa phần của mình → **đối thủ được mô hình như một người chơi hợp lý**.
- Hết giờ (85 ms, lượt đầu 900 ms): chọn nước được thăm nhiều nhất ở gốc cây mình.

### Dự đoán đối thủ
- Nước được thăm nhiều nhất ở gốc **cây đối thủ** = dự đoán nước đi của đối thủ. In kèm lệnh, ví dụ `MOVE 3 4 P:R+B` (dự đoán: đặt bom rồi sang phải) — hiện trong viewer.
- Lượt sau, `sync_check` suy ra nước thật của đối thủ (từ vị trí mới và bom mới) và đếm số lần đoán đúng: `pred_hits=x/y` trong stderr.
- Hiện đoán đúng ~15–25% so với boss: boss không chơi "hợp lý" theo hàm thưởng của mình, và nhiều nước gần như tương đương (đi vòng trái hay phải đều tới cùng chỗ). Dự đoán chủ yếu giúp mình **chọn nước tốt khi đối thủ chơi tốt**, không phải đoán chính xác từng bước.

### Tham số (`search.rs`)
| Hằng số | Giá trị | Ý nghĩa |
|---|---|---|
| `DEPTH` | 14 | số lượt nhìn trước |
| `GAMMA` | 0.95 | chiết khấu: được điểm sớm tốt hơn |
| `UCB_C` | 0.8 | cân bằng khám phá / khai thác |
| `ITEM_VALUE` | 0.6 | giá trị 1 vật phẩm (tính bằng hộp) |
| `POTENTIAL_WEIGHT` | 0.5 | trọng số tiềm năng vị trí ở lá |

Hiệu năng: ~1.500–4.000 vòng lặp/lượt trên server CodinGame trong 85 ms.

## 5. Kết quả test

| Đối thủ | Kết quả |
|---|---|
| Bossonic (boss Wood 3), bot tham lam | thắng 6/6 (vd 26–4) |
| HyperBoss (boss Wood 2), Smitsimax | thắng 3/3: 24–8, 22–8, 21–4 (0 desync) |

## 6. Hạn chế & hướng tiếp theo

- **Chưa né bom**: league sau có sát thương → thêm luật chết vào `game.rs` (người trúng nổ bị loại), phần thưởng âm lớn khi chết. Search tự học né.
- Rollout ngẫu nhiên thuần → có thể thay bằng rollout có định hướng (ưu tiên đi về phía hộp) để tăng chất lượng.
- Tăng số vòng lặp: thay `Vec<Bomb>` bằng mảng cố định, bitboard cho bom, tái sử dụng cây giữa các lượt.
- Tinh chỉnh tham số bằng cách chạy nhiều test game cùng seed (`--seed`).

## 7. Quy trình làm việc

```powershell
cargo test --release
```

```powershell
cargo clippy --release --all-targets
```

```powershell
python scripts/bundle-rust.py
```

```powershell
python scripts/codingame-cli.py test --games 3
```

```powershell
python scripts/codingame-cli.py submit
```

```powershell
python scripts/codingame-cli.py progress
```

`test` lưu log vào `logs/<id>.log` và in tóm tắt: điểm, số dòng `DESYNC`, timeout, số vòng lặp, tỉ lệ dự đoán đúng.
`statement` tải luật hiện tại vào `logs/statement.md` — chạy lại sau mỗi lần thăng hạng.
