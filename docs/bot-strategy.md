# Thuật toán & chiến thuật bot Hypersonic

Code: `src/*.rs` (Rust). CodinGame chỉ nhận 1 file → `scripts/bundle-rust.py` gộp thành `submission/hypersonic-bot.rs`.
League hiện tại: **Gold** (2026-11-24: #1/457 Wood 3 → #1/443 Wood 2 → #1/190 Wood 1 → #2/915 Bronze, trên boss Bossanova #3 → Silver → Gold với submission 41805037; boss Gold: RiverBoss).

| Submission | Ngày | Thuật toán |
|---|---|---|
| 41801444 | 2026-11-24 | Python, tham lam 1 bước |
| 41801457 | 2026-11-24 | Rust, tham lam 1 bước → #1 Wood 3, thăng hạng |
| 41801675 | 2026-11-24 | Rust, Smitsimax + mô phỏng luật Wood 2 (vật phẩm) → #1 Wood 2, thăng hạng |
| 41801876 | 2026-11-24 | + luật Wood 1: tường, bom đối thủ giết người, phần thưởng sống/chết → #1 Wood 1, thăng hạng |
| 41802590 | 2026-11-24 | + luật Bronze: tối đa 4 người, bom mình cũng giết mình; rollout có định hướng; 70 ms/lượt |
| 41803072 | 2026-11-24 | Tinh chỉnh bằng arena: `death 30→5`, `item 0.6→1.5` → hạng 1 cả 6 trận test với boss Bronze |
| 41805037 | 2026-11-24 | Silver: `depth 14→16` (arena 80 trận: 2 người thắng 60% so với 32.5%, 4 người ngang) → lên Gold |
| 41805910 | 2026-11-24 | Gold: bitboard cho bom (cùng hành vi, nhanh hơn ~13% ở 2 người); `nearest`/`far_rollout` có nhưng tắt — hạng 17/259 Gold |
| 41807015 | 2026-11-25 | Gold: sửa tự sát (`play_on` khi ≤ 2 người còn sống) — **hạng 1/259 Gold** (23.77 điểm, boss RiverBoss 22.9 hạng 2), đủ điều kiện lên Legend |
| 41821000 | 2026-11-26 | Legend: ngân sách mỗi lượt 70 → 80 ms (2 trận test 4 người: lượt chậm nhất 87 ms, 0 timeout) — hạng 409/806 Legend (22.26 điểm; 41807015 ở khoảng 447/803) |
| 41824858 | 2026-11-26 | Legend: tham số GA (`depth=15, gamma=0.975, ucb=0.618, item=1.344, death=3.291, potential=0.768, bomb_odds=12`; kiểm tra 5 seed mới: +0.227, 10/10 lượt dương) — hạng 381/807 Legend (22.89 điểm; 41821000: 409/806) |
| 41826394 | 2026-11-27 | Legend: `death_duel=3.291` khi còn 2 người, `death=5` khi đông hơn — hạng 374/807 (23.03 điểm; 41824858: 380/807) |
| 41828857 | 2026-11-27 | Legend thử: bộ `duel` tốt nhất của GA (`logs/ga-duel/`: depth 13, gamma 0.99, item 0.389, death 2.662) — dừng ở 56%, hạng 452/808 → bỏ |
| 41828962 | 2026-11-27 | Legend: chỉ đổi mạng khi còn 2 người (`trade`), cùng chết thì ít hộp hơn bị phạt (`mutual=3.291` ở bộ `duel`) — hạng 443/808 (21.54 điểm) dù tỉ lệ thắng cao hơn ở mọi số người (bảng §7a) |
| 41829180 | 2026-11-27 | Nộp lại đúng code 41826394 để đo nhiễu: hạng 472/808 (20.86 điểm) so với 374 lần đầu → cùng một code lệch ~100 hạng giữa hai lần chấm; 41828962 (443) không kém hơn |
| 41829371 | 2026-11-27 | Nộp lại code 41828962 (trade chỉ khi 2 người): hạng 445/808 (21.43 điểm), lần trước 443 — bản đang chạy |
| 41830036 | 2026-11-27 | Legend: bộ `crowd` từ GA (`logs/ga-crowd/`: depth 13, gamma 0.994, ucb 0.791, item 1.165, death 2.0, win 0.753, potential 1.003, bomb_odds 7; seed mới +0.207, giữ death=5 thì −0.059) — hạng 357/808 (23.49 điểm), nhánh `crowd-ga-death2` |
| 41830880 | 2026-11-27 | Legend: giới hạn item trong `duel` (bom 4, range 5, ×0.25) — hạng ~350/808 (24.0 điểm) |
| 41832260 | 2026-11-27 | Legend: + bộ `duel` khi hết hộp (`duel_no_boxes`), 75 ms mỗi lượt — đang chấm |

## 1. Luật đang áp dụng (Bronze = Silver = Gold)

Silver và Gold không thêm luật mới so với Bronze (đã so sánh statement: chỉ khác phần tóm tắt). Bộ mô phỏng giữ nguyên; 3 trận test ở Silver (2 trận 2 người, 1 trận 4 người) đều 0 desync, 0 timeout.

- Lưới 13×11. `.` sàn, `X` tường (không đi qua, chặn nổ, không phá được), chữ số = hộp (`0` rỗng, `1` chứa vật phẩm tăng tầm, `2` chứa vật phẩm thêm bom).
- **2–4 người chơi**, mỗi người ở một góc, hành động **đồng thời**.
- **Mọi vụ nổ giết người đứng trong tia nổ — kể cả chủ quả bom.**
- Bom nổ sau 8 lượt, tầm nổ `range` (ban đầu 3), nổ dây chuyền.
- Vật phẩm: `1` = +1 tầm nổ (cho bom đặt sau), `2` = +1 bom mang được.
- Thắng = **người cuối cùng sống sót**. Chết cùng lượt → xếp theo số hộp đã phá. Hết 200 lượt, hoặc 20 lượt sau khi hộp cuối bị phá, hoặc trạng thái không đổi 20 lượt → mọi người còn sống coi như bị loại cùng lúc (xếp theo hộp). 100 ms/lượt (lượt đầu 1000 ms).

## 2. Kiến trúc

| File | Vai trò |
|---|---|
| `game.rs` | Bộ mô phỏng luật chính xác (`explode()` + `act()`) |
| `bitboard.rs` | `Bits`: bitboard 143 ô (3 × u64). Dùng cho ô có bom (`bomb_at` O(1) thay vì quét danh sách bom), vùng nổ (`blast`), vùng bị trúng theo từng người chơi trong `explode()` và `danger_map` của rollout. Một ô có thể chứa nhiều bom (hai người đứng chung ô cùng đặt), nên bitboard được dựng lại sau khi bom nổ được gỡ. Cùng seed cho kết quả arena giống hệt trước khi đổi; nhanh hơn ~13% ở 2 người, gần như ngang ở 4 người |
| `game_tests.rs` | 15 unit test cho luật |
| `rollout.rs` | Chính sách rollout: tránh ô trong tầm nổ, thỉnh thoảng đặt bom |
| `search_config.rs` | Một bộ tham số search (`SearchConfig`): ý nghĩa từng tham số, giá trị nền, đặt theo `key=value` |
| `bin/arena/` | Arena local: sinh bản đồ, chơi ván, thống kê (mục 7) |
| `turn_input.rs` | Đọc stdin → `State` |
| `search.rs` | Smitsimax (MCTS tách đôi): vòng lặp search, chọn nước mỗi lượt mô phỏng, chọn nước ở gốc |
| `search_profiles.rs` | `Profiles`: ba bộ tham số bot thật sự chơi (`duel` khi còn ≤2 người hoặc hết hộp, `trio` khi còn 3, `quad` khi còn 4), chọn theo số người còn sống ở gốc (`for_root`; tiền tố `crowd.` đặt cả trio và quad), parse spec của arena/replay |
| `search_tree.rs` | `Tree`: cây của một người chơi — chọn theo UCB1, mở rộng, cộng thưởng, thống kê gốc, giữ cây con giữa hai lượt |
| `reward.rs` | `Tally`: sổ điểm của một lượt lặp — hộp, item, phạt chết / cùng chết / thưởng sống sót, heuristic ở lá, và phần thưởng trả về cho từng người |
| `rng.rs` | Bộ sinh số ngẫu nhiên xorshift của search, chọn bit thứ k (dùng chung với rollout) |
| `bin/gauntlet/` | Bot ứng viên (file thực thi) đấu với các bản cũ `versions/vN/bot.rs`, mỗi bản chạy code của chính nó qua giao thức CodinGame; simulator làm referee (`referee_io.rs`), báo hạng TB theo từng đối thủ. Chạy qua `scripts/gauntlet.py` (tự biên dịch và cache bot vào `target-versions/bots/`) |
| `bin/play/` | Ván chơi theo lượt giữa người (ghế 0) và bot cho `viewer/play.html`: lệnh `new`/`step` qua stdin, trả khung JSON (`frame_json.rs`, dùng chung với `replay <log> json`) |
| `bin/replay/` | Dựng lại một trận từ log: `main.rs` (thế cờ + search ở một lượt), `predict.rs` (`replay <thư mục|log> predict`: chấm dự đoán nước đi đối thủ trên log Legend, log-p của nước thật theo tỉ lệ lượt thăm ở gốc cây đối thủ, so với đoán đều), `timeline.rs` (diễn biến và thói quen đặt bom), `game_log.rs` (đọc log), `export_json.rs` (xuất JSON cho `viewer/replay-viewer.html`) |
| `heuristic.rs` | Heuristic ở lá: tiềm năng vị trí (thuật toán tham lam cũ), diện tích phủ của chuỗi bom |
| `free_quadrant.rs` | Heuristic ở lá cho "góc trống" (từ v9, chỉ bật ở `trio`): góc xuất phát của người không có trong ván hoặc đã chết; giá trị = số thùng trong đó / (số bước + 2), mỗi thùng chắn đường tính thêm `door` bước (`free`, `door`) |
| `sync_check.rs` | So mô phỏng với game thật + đo độ chính xác dự đoán đối thủ (stderr) |
| `main.rs` | Vòng lặp, quản lý thời gian, in lệnh |

## 3. Bộ mô phỏng — nền tảng của mọi thuật toán tìm kiếm

Search chỉ tốt khi mô phỏng **giống hệt** server. Mỗi lượt chia 2 pha để chọn nước đi hợp lệ chính xác:

1. `explode()`: mọi bom −1; bom về 0 nổ ngay, nổ dây chuyền. Tia nổ = ô tâm + `range−1` ô mỗi hướng, dừng ở (và tính cả) hộp / vật phẩm / bom, dừng **trước** tường. Hộp trúng: +1 điểm cho **mỗi** chủ của vụ nổ trúng nó. Vật phẩm trên sàn trúng nổ bị phá. Người chơi đứng trong tia nổ (của bất kỳ ai, kể cả mình) bị loại; người chết chỉ còn nước "đứng yên". Tối đa 4 người chơi (`P = 4`); người không có trong input = `alive: false`.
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
  - **Sống/chết**: người bị loại bị trừ `death_value` (5 hộp); còn ≤ 1 người → mô phỏng dừng. Nhờ cây UCB riêng của đối thủ cố tối đa phần của nó, search tự tìm cách **né bom và gài bẫy** đối thủ, không cần luật né bom viết tay.
  - Ở pha cho bom còn lại nổ hết sau lá, người chơi đứng yên → bỏ qua cái chết ở pha này (thực tế họ vẫn né được).
- Lan truyền ngược: mỗi người chơi `p` nhận `r_p = điểm_p − trung bình điểm các người chơi khác` (2 người → đúng bằng zero-sum). Mỗi bên đều cố tối đa phần của mình → **đối thủ được mô hình như một người chơi hợp lý**.
- **Rollout** (ra khỏi cây): không còn ngẫu nhiên thuần. Từ Bronze bom mình cũng giết mình; rollout ngẫu nhiên (một nửa số nước là đặt bom) tự sát liên tục làm search sợ đặt bom. `rollout.rs` chọn ngẫu nhiên trong các nước đi ra **ngoài tầm nổ của mọi quả bom** (nếu có), và chỉ đặt bom với xác suất 1/8.
- Hết giờ (70 ms, lượt đầu 900 ms — 85 ms từng bị timeout trên máy CodinGame): chọn nước được thăm nhiều nhất ở gốc cây mình.

### Dự đoán đối thủ
- Nước được thăm nhiều nhất ở gốc **cây của từng đối thủ** = dự đoán nước đi của đối thủ đó. In kèm lệnh, ví dụ `MOVE 3 4 P:1R+B,2S` (dự đoán: người 1 đặt bom rồi sang phải, người 2 đứng yên) — hiện trong viewer.
- Lượt sau, `sync_check` suy ra nước thật của đối thủ (từ vị trí mới và bom mới) và đếm số lần đoán đúng: `pred_hits=x/y` trong stderr.
- Hiện đoán đúng ~15–25% so với boss: boss không chơi "hợp lý" theo hàm thưởng của mình, và nhiều nước gần như tương đương (đi vòng trái hay phải đều tới cùng chỗ). Dự đoán chủ yếu giúp mình **chọn nước tốt khi đối thủ chơi tốt**, không phải đoán chính xác từng bước.

### Tham số (`search_config.rs`, `SearchConfig::default()`)
| Hằng số | Giá trị | Ý nghĩa |
|---|---|---|
| `depth` | 16 | số lượt nhìn trước |
| `gamma` | 0.95 | chiết khấu: được điểm sớm tốt hơn |
| `ucb_c` | 0.8 | cân bằng khám phá / khai thác |
| `item_value` | 1.5 | giá trị 1 vật phẩm (tính bằng hộp) — tinh chỉnh bằng arena (cũ 0.6) |
| `potential_weight` | 0.5 | trọng số tiềm năng vị trí ở lá |
| `bomb_odds` | 8 | rollout đặt bom 1/8 số lượt |
| `death_value` | 5 | phạt khi bị loại — tinh chỉnh bằng arena (cũ 30: quá sợ chết, phá ít hộp) |

Hiệu năng: ~1.500–4.000 vòng lặp/lượt trên server CodinGame trong 85 ms.

## 5. Kết quả test

| Đối thủ | Kết quả |
|---|---|
| Bossonic (boss Wood 3), bot tham lam | thắng 6/6 (vd 26–4) |
| HyperBoss (boss Wood 2), Smitsimax | thắng 3/3: 24–8, 22–8, 21–4 (0 desync) |
| Bossura (boss Wood 1), Smitsimax + luật chết | thắng 4/4, **cả 4 trận tiêu diệt boss** (lượt 76–125), 0 desync |
| Boss Bronze, 2 người | 1 thắng (tiêu diệt boss), 1 hoà-thua (cùng chết, ít hộp hơn), 0 desync |
| Boss Bronze, 4 người | sống sót đến cuối nhưng phá ít hộp (5–7 so với 13–24) → hạng 2–4, 0 desync |
| Boss Silver (chưa có submit mới), 2 người / 4 người | 2 trận 2 người: 1 tiêu diệt boss, 1 thắng 17–13 hộp; 1 trận 4 người: hạng 2 (11 hộp so với 12); 0 desync |
| Boss Silver, depth 16 | 2 người: 1 thắng, 1 thua hộp 15–22, 1 thua (chết); 4 người: hạng 1 cả 2 trận; 0 desync |
| Boss Bronze, sau tinh chỉnh arena | **hạng 1 cả 6 trận** (3 trận 2 người — 2 lần tiêu diệt boss; 3 trận 4 người — 12–17 hộp, nhiều nhất) |

## 6. Hạn chế & hướng tiếp theo

- ~~Phá hộp kém ở Bronze~~ — đã sửa bằng arena: nguyên nhân chính là `death_value = 30` quá lớn (xem mục 7).
- Với 4 người chỉ ~1.000–3.000 vòng lặp/lượt → tăng tốc mô phỏng (mảng cố định thay `Vec<Bomb>`, bitboard) sẽ giúp thêm.
- Chưa mô phỏng luật kết thúc "20 lượt sau khi hết hộp" (ít ảnh hưởng với độ sâu 14).
- Rollout ngẫu nhiên thuần → có thể thay bằng rollout có định hướng (ưu tiên đi về phía hộp) để tăng chất lượng.
- Tăng số vòng lặp: thay `Vec<Bomb>` bằng mảng cố định, bitboard cho bom, tái sử dụng cây giữa các lượt.
- Tinh chỉnh tham số bằng cách chạy nhiều test game cùng seed (`--seed`).

## 7. Arena local (tinh chỉnh không tốn lượt test)

`src/bin/arena/` cho các biến thể bot đấu với nhau bằng chính bộ mô phỏng (đã 0 desync với server), chạy song song trên mọi nhân CPU.

- `map_gen.rs`: bản đồ giống thật (lấy từ dòng `MAP` bot in ra stderr ở lượt đầu): tường ở mọi ô x lẻ & y lẻ; 30–65 hộp đối xứng 2 trục, ~1/3 rỗng / tăng tầm / thêm bom; xuất phát 0:(0,0) 1:(12,10) 2:(12,0) 3:(0,10).
- `match_runner.rs`: chơi 1 ván đến khi còn ≤ 1 người, hết 200 lượt, hoặc 20 lượt sau khi hết hộp. Xếp hạng như referee: chết muộn hơn thắng; cùng lượt / hết giờ → nhiều hộp hơn.
- `main.rs`: mỗi bản đồ chơi 2 lần đổi ghế (không bên nào được góc tốt hơn); 4 người: ghế A, B, A, B. Mỗi nước đi dùng **số vòng lặp cố định** (`--iters`) thay cho thời gian → kết quả lặp lại được, không phụ thuộc máy bận.
- Tham số biến thể: `SearchConfig::parse` nhận `depth, gamma, ucb, item, death, potential, bomb_odds, opp_trees` (vd `--b "death=15,opp_trees=false"`). Mặc định = bot đang nộp.

```powershell
cargo run --release --bin arena -- --games 40 --players 2 --iters 4000 --b "death=15"
```

Kết quả in: số ván thắng tuyệt đối, hạng trung bình, hộp/ghế, số lần chết/ghế cho A và B. Arena tự đấu dễ "học tủ" lối chơi của chính mình → biến thể thắng phải được kiểm lại với boss trên CodinGame trước khi nộp.

### Kết quả tinh chỉnh (2026-11-24, 40 ván/biến thể, 4000 vòng lặp/nước 2 người, 2000 cho 4 người)

Số ván thắng tuyệt đối B so với A (log: `logs/arena-round*.txt`):

| Vòng | A | B | 2 người | 4 người |
|---|---|---|---|---|
| 1 | mặc định | `death=10` | **39–1** | **34–4** |
| 1 | mặc định | `death=60` | 5–35 | 4–32 |
| 1 | mặc định | `depth=10` / `depth=18` | 1–38 / 7–28 | 2–33 / 7–29 |
| 1 | mặc định | `opp_trees=false` | 17–20 | 16–17 |
| 1 | mặc định | `bomb_odds`, `potential`, `item`, `ucb` | chênh nhỏ | chênh nhỏ |
| 2 | `death=10` | `death=5` | **32–6** | **27–6** |
| 2 | `death=10` | `death=2` | 4–36 (chết 0.9/ván) | 33–4 |
| 2 | `death=10` | `death=10,item=1.5` | 27–8 | 27–8 |
| 3 | `death=5` | `death=5,item=1.5` | **22–15** | **25–13** |
| 3 | `death=5` | `death=7,item=1.5` / `item=2.5` / `death=3.5` | thua | ≈ / thắng nhẹ |
| S1 (Silver, 40 ván) | `death=5,item=1.5` | `depth=16` | 20–15 | 17–10 |
| S1 | như trên | `potential=1.0` | 13–21 | 17–7 |
| S1 | như trên | `death=2` / `death=8` | 4–36 / 21–17 | 27–9 / 7–26 |
| S1 | như trên | `item=2.5`, `gamma` 0.9/0.98, `ucb=0.6`, `bomb_odds=6` | thua / ≈ | ≈ |
| S2 (80 ván) | như trên | `depth=16` | **48–26** | 25–28 |
| S2 | như trên | `depth=16` + `potential` 0.75/1.0 | ≈ | ≈ |
| S2 | như trên | `depth=16,death=4` | 29–45 | 39–22 |
| S2 | như trên | `depth=18,potential=1.0` | 43–31 | 31–32 |
| N (40 ván) | `depth=16` | `nearest=1`, cùng 6000 lượt lặp | — | 16–20, chết 0.43 so với 0.35/ghế |
| N | như trên | `nearest=1`, 21000 lượt lặp (≈ nhanh hơn 3.5×) | — | 17–18, hạng TB 2.53 so với 2.21, chết 0.59 so với 0.30 |
| N | như trên | `nearest=1`, 10000 lượt lặp, 3 người | — | 17–18 (hạng TB 1.87 so với 1.98) |
| N2 (80 ván, 4 người, 6000 lượt lặp) | `depth=16` | `nearest=2` (đối thủ xa đứng yên), seed 17 / 23 | — | 35–21 / 25–36 → gộp 60–57, hoà |
| N2 | như trên | `nearest=1,far_rollout=true`, seed 23 | — | 26–40, chết 0.51 so với 0.36/ghế |
| N2 | như trên | `nearest=2,far_rollout=true`, seed 23 / 29 | — | 43–24 (hạng TB 2.20 so với 2.39) / 33–28 (hạng TB 2.34 so với 2.24) |
| R (120 ván, 4 người, **20 ms/nước**) | mặc định | `radius=r,far_rollout=true`, seed 7: r=3/4/5/6/8/10 | — | 44–56 / 45–53 / 38–59 / 54–39 / 51–49 / 48–46 (B–A) |
| R | như trên | `radius=6` seed 11 / 13; `radius=7` seed 11 / 13 | — | 49–46 (hạng TB 2.42 so với 2.28) / 43–57; 47–52 / 41–59 → thua
| WB (120 ván, 20 ms/nước) | mặc định | `waste=0.15` / `0.3` / `0.6` (phạt mọi bom không có hộp mới), seed 7 | 55–56 / 43–64 / 41–72 | kém hơn |
| WB | như trên | `waste=0.3,waste_last=true` (chỉ phạt khi đó là quả bom cuối), seed 7 / 11 / 13 | 55–50 / 54–51 / **63–45** → gộp 172–146 | 45–45 / 47–51 / 41–54 |
| WB | như trên | `waste=1.0,waste_last=true`, seed 7 | 55–51 | 37–60 |
| IT (120 ván, 20 ms/nước) | mặc định (`item=1.5`) | `item=0.5` / `1.0`, seed 7 | 59–52 / 59–51 | 47–55 / 39–58 |
| IT | như trên | `item_duel=0.5` (chỉ khi còn 2 người), seed 11 / 13 | 49–62 / 52–60 | 47–54 / 51–47 (seed 7 / 11) |
| IT | như trên | `item_duel=1.0`, seed 11 / 13 | 53–56 / 44–59 | — |
| MU (120 ván, 20 ms/nước) | mặc định | `mutual=5` (phạt người ít hộp hơn khi chết cùng lượt), seed 7 / 11 / 13 | 58–54 / 55–55 / 50–62 | 56–34 / 60–44 / 44–49 |
| MU | như trên | `mutual=15`, seed 7 / 11 / 13 | 50–62 / 51–64 / 44–62 (chết nhiều hơn) | — |
| MU | như trên | `mutual=5`, chỉ trừ người thua (không cộng cho bên kia), seed 7 / 11 / 13 | 50–59 / 52–58 / 45–57 | 48–46 / 44–50 / 50–42 |
| FR (120 ván, 20 ms/nước) | mặc định (`bomb_odds=8`) | `fresh_odds=2` / `4` (rollout đặt bom 1/k khi vùng nổ có hộp mới), seed 7 | 52–59 / 52–58 | 46–53 / 34–59 |
| FR | như trên | `fresh_odds=2,bomb_odds=32` / `fresh_odds=1,bomb_odds=32` / `fresh_odds=3,bomb_odds=1000` | 39–70 / 41–75 / 41–65 | 35–64 / 32–68 / 38–56 |
| RT (120 ván, 20 ms/nước) | mặc định | `reuse=true` (giữ cây giữa các lượt, chưa giảm thống kê), seed 7 / 11 | 16–100 / 12–104 (chết 0.74–0.79/ghế) | 33–65 / 34–70 |
| RT | như trên | `reuse=true,reuse_keep=k` (giữ k phần lượt thăm, bỏ nhánh hết lượt thăm), k = 0 / 0.2 / 0.5 | 61–48 / 36–79 / 45–69 | — |
| W (2p 80 ván, 4p 40 ván) | `depth=16` | `win=10` / `20` / `30` (thưởng người sống cuối cùng) | 20–59 / 14–66 / 12–68 | 7–23 / 14–18 / 8–20 |
| PO | như trên | `play_on=true`, seed 37 / 41 | **42–29 / 43–30**, chết 0.28 so với 0.50/ghế | 13–18 / 32–26 (hạng TB kém hơn 0.04 / 0.16) |
| PO | như trên | `play_on=true,death=10` | 24–53 | 5–31 |

Silver: chọn `depth=16` (thắng rõ ở 2 người, ngang ở 4 người); log `logs/arena-silver-round*.txt`.

`nearest=k` (chỉ mô phỏng mình + k đối thủ gần nhất theo Manhattan; đối thủ xa không có cây, không tính vào phần thưởng, đứng yên — hoặc chạy rollout với `far_rollout=true`). Chỉ có tác dụng khi còn nhiều đối thủ hơn k. `nearest=1`: nhanh hơn ~3.5× ở 4 người nhưng chết gần gấp đôi, có rollout vẫn thua. `nearest=2` đứng yên: hoà. `nearest=2,far_rollout=true`: 160 ván gộp 76–52 số ván thắng nhưng hạng TB gần bằng (2.27 so với 2.32) → chưa đủ chắc để đổi mặc định (vẫn `nearest=0`). Arena có thêm `--iters-b` để cho biến thể B số lượt lặp riêng khi so sánh công bằng theo thời gian.
 `radius=r` (chỉ mô phỏng đối thủ trong khoảng cách Manhattan ≤ r, đối thủ xa chạy rollout): so theo thời gian thật (`--ms 20`) — r ≤ 5 thua rõ (không kịp tránh bom của đối thủ ở 4–6 ô), r ≥ 8 hoà (gần như ai cũng trong tầm), r = 6 thắng ở seed 7 nhưng thua khi chạy lại ở seed 11/13 → nhiễu; giữ `radius=0`. Arena có thêm `--ms N` (ngân sách thời gian mỗi nước thay cho số lượt lặp).
 `waste=v` (trừ v hộp khi đặt bom mà vùng nổ không có hộp nào chưa bị bom khác nhắm; `waste_last=true`: chỉ khi đó là quả bom còn lại cuối cùng): phạt mọi bom thì kém rõ (bom "phí" vẫn có ích để chặn đường, dọn lối). Bản `waste_last` thắng nhẹ ở 2 người trong arena; phát lại 41 trận 2 người Legend thật (`replay_game_id`, cùng đối thủ/seed): bản hiện tại thắng 22, bản `waste_last` thắng 24 (11 trận đổi thua→thắng, 9 trận ngược lại) → khác biệt nằm trong nhiễu. Giữ mặc định `waste=0`.
 `item_duel=v` (giá trị vật phẩm khi chỉ còn 2 người sống): giảm `item` thua ở 4 người, ở 2 người thắng seed 7 nhưng thua seed 11/13. Phát lại 41 trận 2 người Legend: `item=1.5` thắng 22, `1.0` thắng 25 (12 đổi thua→thắng, 9 ngược lại), `0.5` thắng 22 → nhiễu. Giữ `item_duel=1.5`.
 `mutual=v`: người chơi chết cùng lượt được xếp theo số hộp, nhưng phạt chết của hai bên triệt tiêu nhau trong phần thưởng → bot không phân biệt đổi mạng khi đang hơn hay đang thua. Thêm `State::scored` (số hộp đã phá của mỗi người; `explode()` cộng dồn, bot thật lấy từ `SyncCheck` vì input không có) và trừ v hộp cho người ít hộp hơn khi chết cùng lượt. Arena: hoà ở 2 người, `v=15` làm bot đang hơn chủ động đổi mạng nên chết nhiều hơn. Phát lại 110 trận Legend với `mutual=5`: 2 người thắng 16 so với 22 (13 trận thắng→thua, 7 ngược lại), 3 người hạng TB 0.82 so với 1.03, 4 người 1.37 so với 1.33 → không tốt hơn rõ, giữ `mutual=0`.
 `fresh_odds=k` (rollout đặt bom có chủ đích): kém rõ ở mọi mức, phá ít hộp hơn chứ không nhiều hơn → bom ngẫu nhiên trong rollout có ích (mô phỏng đối thủ nguy hiểm hơn, chặn đường). `reuse=true` (giữ nhánh con của nước thật làm gốc lượt sau, `search_tree.rs`): thống kê cũ được thu trước khi biết nước thật của đối thủ, lượt lặp mới không lật lại được khi có mối nguy mới → chết nhiều; giảm thống kê vẫn thua, `reuse_keep=0` (tương đương không giữ) hoà → code đúng, giữ cây không có lợi. Cả hai để tắt.
Kết luận: phạt chết 30 hộp làm bot co cụm, phá ít hộp; ~5 hộp cân bằng giữa liều và an toàn. Smitsimax đầy đủ (`opp_trees=true`) vẫn tốt hơn hoặc ngang việc chỉ mô phỏng đối thủ bằng rollout, và giữ được dự đoán đối thủ.

Giá trị item theo loại (`bomb_item`/`bomb_cap`/`bomb_extra`, `range_item`/`range_cap`/`range_extra`; `item` đặt cả hai), arena 120 ván, 20 ms, seed 7 / 11, hạng TB B lợi hơn A: chỉ giới hạn bom (`bomb_cap=4`) 2p −0.02/−0.10, 4p −0.03/−0.07; chỉ giới hạn range (`range_cap=5`) 2p +0.14/−0.01, 4p −0.06/−0.11; **cả hai (×0.25 sau mốc) 2p +0.19/+0.30**, 4p −0.09/+0.08; `range_item=0.7` không mốc ±0.04. Mặc định tắt (plans/261127-1317-bomb-item-diminishing-value).

Kế hoạch mở đầu (`src/opening.rs`, `plan_depth`/`plan_far`/`plan_margin`): lượt đầu dành 650/900 ms lập kế hoạch 15 lượt bằng search solo sâu 24 (từng lượt một: một search duy nhất chỉ cho đường đi ~4 lượt), sau đó chơi nước trong kế hoạch khi đúng ô, không ai trong 6 ô và kém nước của search ≤ `plan_margin`. Arena 120 ván, 20 ms, lượt đầu 225 ms (`--first-ms`), seed 7 / 11: `plan_depth=24` 2p +0.06/−0.03, 4p 0.00/0.00; `plan_margin=0.25` 2p −0.09/−0.01, 4p +0.11/−0.02; số hộp không đổi → không có lợi, để tắt.

Bộ `duel` khi đã hết hộp (`duel_no_boxes`, còn ≥ 3 người): hộp không còn đổi được, chỉ thứ tự bị loại quyết định. Arena 120 ván, 20 ms, seed 7 / 11 / 13, hạng TB B lợi hơn A: 3p +0.18 / +0.02 / +0.06, 4p +0.04 / +0.13 / +0.18, chết ít hơn (3p 0.23 so với 0.27 mỗi ghế) → bật.

Kiểm tra bị nhốt (`trap_near`, `src/trap_check.rs`: đối thủ đặt bom ở ô đi tới được trong ≤ 2 lượt khi đã có bom, gồm cả bom được trả lại): tránh được cả 5 lần chết đã phân tích, nhưng arena 120 ván, 20 ms, `trap_near=3` thua rõ — 2p −0.18 / −0.25, 4p −0.52 / −0.35 (seed 7 / 11), dù chết ít hơn (4p 0.05 so với 0.09 mỗi ghế): quá bi quan, bot bỏ nước tốt để né nguy cơ hiếm. Để tắt.

Cách đặt bom (`scripts/bomb-placement-stats.py`, đọc `replay <log> timeline`): 10 trận test 4 người với top 10 (`logs/top10-games/`) — top 10 cũng đặt nhiều bom không trúng hộp mới (25–60%), kề một bom khác 6–35% (kề bom của chính mình 6–30%), nằm trong tầm nổ bom khác 31–61%, mỗi quả 0.6–1.3 hộp; bot mình 57% / 38% (36%) / 48% / 0.58. Người chơi giữa Legend (LuckyJ., Buyanbat, trận xếp hạng của mình) thì gần như không đặt kề (3–7%) và không phí (0–1%). Vậy đặt bom kề nhau / bom ép không phải điểm yếu riêng; khác biệt chính là bom kề bom của chính mình (36% so với trung bình ~16% của top 10).

Thưởng phủ ô của chuỗi bom (`chain`, mỗi ô phủ bởi các chuỗi có bom của mình nếu nổ ngay, `heuristic::chain_coverage`, cộng ở lá): arena 120 ván, 20 ms, seed 7 / 11, hạng TB B lợi hơn A — `chain=0.02` 2p +0.19/−0.07, 4p +0.01/+0.05; `0.05` 2p −0.14/−0.21, **4p +0.24/+0.08** (chết 0.08–0.09 so với 0.12–0.17 mỗi ghế); `0.1` 2p −0.18/−0.02, 4p −0.15/−0.09 (ít hộp hơn). `crowd.chain=0.05` trên 5 seed mới: −0.004 → nhiễu, để tắt.

## 7a. Tuning bằng GA

Bot có hai bộ tham số (`Profiles` trong `src/search_config.rs`): `duel` khi còn ≤ 2 người sống (từ đầu trận 2 người, hoặc cuối trận 3–4 người) và `crowd` khi còn ≥ 3 người. Mỗi lượt `Search::run` chọn bộ theo số người sống ở gốc. Trong spec của arena, khoá không tiền tố đặt cả hai bộ, `duel.x=v` / `crowd.x=v` chỉ đặt một bộ. GA dò từng bộ riêng: `--profile duel` đấu 2 người, `--profile crowd` đấu 3 và 4 người (khi trận còn 2 người thì cả hai bên dùng bộ `duel` mặc định, nên chỉ bộ `crowd` được đánh giá). Lần chạy GA đầu tiên (`logs/ga/`) dò một bộ chung cho cả hai.

`python scripts/ga-tune.py --profile duel|crowd|trio|quad [--pop 12] [--elite 3] [--gens 8] [--games 120] [--ms 20] [--players ...] [--out logs/ga-<profile>]` dò 8 tham số (`depth`, `gamma`, `ucb`, `item`, `death`, `win`, `potential`, `bomb_odds`; miền và giá trị mặc định ở `SPACE` đầu file) bằng arena:

- Mỗi cá thể đấu bản mặc định (`--b <cá thể>`, có đổi ghế) ở 2 và 4 người. Fitness = trung bình `(hạng TB của A − hạng TB của B) / (số người − 1)` qua mọi lượt đấu; > 0 là hơn bản mặc định.
- Mọi cá thể trong một thế hệ dùng cùng seed. Cá thể giữ lại (`--elite`) đấu lại ở seed của thế hệ mới, nên điểm "gặp may" một lần bị pha loãng. Thế hệ 0 có bản mặc định làm mốc (fitness ≈ 0).
- Lai đều từng gen, chọn bằng tournament 3, đột biến Gauss (σ = 15% miền, xác suất 0.4 mỗi gen).
- Lưu `state.json` sau mỗi lần đánh giá: chạy lại cùng lệnh để tiếp tục. Log ở `ga.log`.
- Thời gian: mỗi cá thể ≈ 3.5 phút (120 ván 2 người + 120 ván 4 người, 20 ms/nước, 8 luồng); 12 × 8 thế hệ ≈ 5–6 giờ.

Trước khi submit, kiểm tra bản tốt nhất trên seed chưa dùng: `python scripts/ga-tune.py --validate "depth=17,item=1.2" --seeds 5` (5 seed × 2 và 4 người, in fitness trung bình).

Ablation bộ GA (`logs/ga/ablation.txt`; A = bộ GA, B = bộ GA nhưng trả **một** tham số về giá trị cũ; seed 31 và 47, 120 ván mỗi lượt; "thua" = hạng chuẩn hoá B kém hơn A, nhiễu khoảng ±0.07):

| Trả về giá trị cũ | Thua 2 người | Thua 4 người | Hộp/ghế A–B (2p) | Chết/ghế A–B (2p) |
|---|---|---|---|---|
| tất cả | +0.150 | +0.237 | 23.4–21.5 | 0.36–0.32 |
| `death=5` | **+0.255** | **+0.150** | 23.5–21.4 | 0.41–0.33 |
| `gamma=0.95` | +0.090 | +0.007 | 22.5–22.2 | 0.41–0.40 |
| `depth=16`, `ucb=0.8`, `item=1.5`, `potential=0.5`, `bomb_odds=8` | −0.08 … +0.03 | −0.04 … +0.06 | ≈ bằng nhau | ≈ bằng nhau |

Phần lớn lợi thế đến từ phạt chết thấp hơn (5 → 3.3). Mô phỏng bi quan: các nhánh chưa có cây chơi theo rollout (có đặt bom ngẫu nhiên), nên rủi ro chết trong mô phỏng cao hơn thực tế, và phạt 5 làm bot né những ô có hộp nhưng thực ra an toàn. Với phạt 3.3, bot phá thêm khoảng 2 hộp mỗi ván và chỉ chết nhiều hơn một chút (0.41 so với 0.33 mỗi ghế ở 2 người). `gamma=0.975` giúp thêm ở 2 người (nhìn xa hơn: trọng số cuối đường 0.68 so với 0.44). Các tham số còn lại trong mức nhiễu: GA trôi chúng đi mà không có tác dụng rõ.

Trên Legend thì khác (toàn bộ trận xếp hạng, `logs/battles/<submission>/`): bản GA chết nhiều hơn hẳn ở mọi số người, thắng nhiều hơn khi đấu 2 người nhưng thua nhiều hơn khi đấu 4 người.

| Submission | 2 người: trận / thắng / hạng TB / mình chết / đối thủ chết | 3 người | 4 người |
|---|---|---|---|
| 41821000 (death 5) | 28 / 43% / 0.57 / 14% / 32% | 39 / 41% / 0.79 / 13% / 32% | 47 / 30% / 1.28 / 4% / 29% |
| 41824858 (GA, death 3.3) | 38 / 68% / 0.32 / 34% / 66% | 33 / 39% / 0.88 / 27% / 36% | 39 / 21% / 1.51 / 18% / 32% |
| 41826394 (death_duel 3.3, death 5) | 33 / 52% / 0.48 / 24% / 48% | 38 / 34% / 0.89 / 29% / 45% | 39 / 21% / 1.41 / 13% / 36% |
| 41828962 (trade chỉ khi 2 người) | 38 / 74% / 0.29 / 37% / 66% | 37 / 49% / 0.78 / 16% / 28% | 35 / 31% / 1.37 / 11% / 15% |
| 41829371 (như 41828962) | 36 / 53% / 0.47 / 39% / 47% | 42 / 33% / 1.02 / 17% / 27% | 32 / 34% / 1.12 / 6% / 25% |
| 41830036 (crowd GA, death 2) | 49 / 51% / 0.49 / 39% / 55% | 33 / 24% / 1.12 / 33% / 20% | 28 / 39% / 0.96 / 14% / 29% |

Đấu tay đôi, bot liều hơn và đối thủ chết gấp đôi, nên thắng nhiều hơn. Khi đông người, đối thủ thật nguy hiểm hơn bot tự đấu trong arena, nên liều hơn chỉ làm mình chết nhiều hơn. Mẫu nhỏ (30–50 trận mỗi ô). 41826394 chơi đấu tay đôi giống hệt 41824858 nhưng chỉ thắng 52% so với 68%: nhiễu mỗi ô thực tế khoảng ±15%, nên bảng này chỉ gợi ý, không chứng minh. Hạng tổng của ba bản (409 → 380 → 374) cũng chỉ chênh trong mức dao động khi chấm.

## 7b. Replay một trận thật

`cargo run --release --bin replay -- logs/<game>.log <turn> [--iters N] [--cfg key=value,...]` dựng lại trận từ log test game (cần dòng `MAP` trên stderr của bot, chỉ có trong test game) bằng bộ mô phỏng, in bản đồ, bom, người chơi ở lượt `turn` (lượt thứ t của bot, frame 2t+1 khi 2 người) và thống kê gốc của search (số lượt thăm, phần thưởng TB mỗi hành động).

Ví dụ trận 928445002 (bot tự sát ở frame 77): ở lượt 36 bot còn đường thoát (lên rồi rẽ sang hàng 2) nhưng search chọn đi xuống vào ngõ cụt trong vùng nổ bom của chính mình (`down` 19939 lượt thăm, −0.435; `up` 33, −0.856). Nguyên nhân: khi 2 người, chết làm mô phỏng kết thúc (`alive_count ≤ 1`) nên điểm của đối thủ bị "đóng băng"; khi bot đang thua hộp, chết sớm với phạt chỉ 5 hộp trông có lợi hơn sống tiếp. Với `death=15` hoặc `30` bot chọn thoát.

Sửa: `play_on=true` (mặc định từ 2026-11-25): khi gốc còn ≤ 2 người sống, mô phỏng chạy tiếp sau khi một bên chết để người sống tiếp tục được cộng hộp; chỉ dừng khi không còn ai. Lượt 36 của trận trên giờ chọn `up` (thoát). Thử `win` (thưởng người sống cuối) thay thế: hết tự sát nhưng thụ động, thua đậm cả arena lẫn boss Gold (4/4 ván 2 người thua hộp 7–13 so với 25–37, cùng seed bản cũ thắng 3) → bỏ (`win=0`). Với 4 người ở gốc `play_on` làm hạng TB hơi kém nên chỉ bật khi ≤ 2 người.

Còn tồn tại: hai bên cùng chết một lượt thì phạt chết triệt tiêu nhau, nên bot sẵn sàng đổi mạng khi ngang hộp (gặp 2 lần trong test với boss Gold: hoà 20–20, thua 23–25).

Xem replay offline: `replay <log> json > <file>.json` xuất mọi lượt (ô, bom, người chơi, số hộp, nước đi; lượt t = thế cờ bot đọc ở nước thứ t, như `replay <log> t`). Mở `viewer/replay-viewer.html` trong trình duyệt (không cần mạng, không cần server; hình tự vẽ bằng canvas trong `replay-sprites.js`, luật nổ và nổ dây chuyền trong `replay-blast.js`), kéo thả file JSON vào. Ô cam nhấp nháy: sẽ nổ ở đầu lượt sau; chuyển lượt có hoạt cảnh di chuyển và lửa nổ. Phím ← → đi từng lượt, Space chạy/dừng. Biểu đồ đầu cột bên phải (`replay-chart.js`): số hộp từng người theo lượt, dấu × là lượt chết, dòng chữ cho chênh lệch hộp của mình với người dẫn đầu còn sống; bấm hoặc kéo để nhảy lượt. Mục "Bot search at this turn" (`replay-search.js`, `/api/search`): số lượt thăm và giá trị trung bình từng nước đi ở gốc, cùng dự đoán nước đi đối thủ so với nước thật, chạy bằng đúng phiên bản đã chơi trận đó (thư mục `logs/battles/<submission>` tra trong `versions/**/info.txt`; `scripts/version_replay.py` dựng `replay` của commit đó một lần vào `target-versions/<commit>/`). Thư mục không ứng với phiên bản nào thì chạy bằng `src/` hiện tại. Vòng đỏ nét đứt trên bom: quả bom không phá được hộp nào cho chủ của nó (trường `placed` trong `replay <log> json`, tính bằng `timeline::bomb_worth`); thẻ người chơi ghi tỉ lệ bom như vậy tới lượt đang xem. Phím nhảy (`replay-nav.js`, Shift = lùi): D lượt chết, B bom của mình, W bom của mình không phá hộp nào, G lượt đổi người dẫn hộp. Thanh địa chỉ giữ `#log=<đường dẫn>&t=<lượt>` để mở lại đúng chỗ. Khi mở "Bot search", mũi tên trên bàn cờ là nước dự đoán của từng đối thủ (nét đứt + mũi tên trắng = đối thủ đi khác). Nút "Stats" (`viewer/stats.html`, `/api/stats`): một bảng: mỗi submission một dòng, thắng / hạng TB / chết theo 2, 3, 4 người, chênh lệch so với dòng tham chiếu (bấm một dòng để chọn, ★), tối đa 8 submission đã tải (`codingame-cli.py battles`); "More metrics" cho đối thủ chết, thua khi đã chết, lượt chết. Nút "Play vs bot" (`viewer/play.html`): chơi theo lượt với 1–3 bot (cấu hình mặc định trong `src/`), phím mũi tên để đi, Space một mình = đặt bom đứng yên, giữ Space + mũi tên = đặt bom rồi chạy, Enter = đứng yên một lượt, U/Backspace = lùi một lượt (lệnh `undo` của `play`). Mỗi ván là một tiến trình `play` (`src/bin/play`, bản đồ của arena) do `scripts/play_session.py` quản lý; tối đa 4 ván cùng lúc, ván bỏ không 30 phút thì bị dọn. Xuất cả thư mục trận:

Duyệt mọi log mà không xuất từng file: chạy server cục bộ (chỉ 127.0.0.1, chỉ đọc `logs/`), mở http://127.0.0.1:8765/. Cột trái chọn thư mục log (có nhãn version/thử nghiệm lấy từ `versions/**/info.txt`), lọc theo số người và kết quả, bấm một trận để xem; phím `[` `]` sang trận trước/sau. Server build `replay` vào `target-viewer/` (không đụng `target/` của arena/GA).

```powershell
python scripts/replay-server.py --open
```

Hoặc bấm đúp `run-replay-viewer.bat` ở thư mục gốc (tự thêm cargo vào PATH, build, mở trình duyệt; giữ cửa sổ mở trong lúc xem, đóng để tắt server). Bấm lần nữa khi server đang chạy thì chỉ mở lại trang.

## 8. Quy trình làm việc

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
python scripts/codingame-cli.py test --games 2 --players 4
```

```powershell
python scripts/codingame-cli.py submit
```

```powershell
python scripts/codingame-cli.py progress
```

`test` lưu log vào `logs/<id>.log` và in tóm tắt: điểm, số dòng `DESYNC`, timeout, số vòng lặp, tỉ lệ dự đoán đúng.
`statement` tải luật hiện tại vào `logs/statement.md` — chạy lại sau mỗi lần thăng hạng.

## 9. Version

Từ 2026-11-27, bản 41832260 là **v1**. Quy ước:

- **Version** = một bản đã submit và tốt hơn version trước trên Legend (so tỉ lệ thắng / chết theo số người trên ~110 trận xếp hạng, không chỉ hạng, vì hạng lệch ±100 giữa hai lần chấm). Bản tốt hơn thì tăng số: v2, v3, ...
- Mỗi version có thư mục `versions/vN/`:
  - `bot.rs` — đúng file đã submit;
  - `info.txt` — submission id, commit (có git tag `vN`), nội dung so với version trước, kết quả Legend;
  - `experiments/<tên>/` — mọi bản thử nghiệm phát triển trên nền vN: `info.txt` (ý tưởng, key/commit, kết quả, kết luận), `bot.rs` nếu đã submit hoặc test trên CodinGame, kết quả arena (`arena.txt`, ...).
- Tạo `bot.rs` cho version hoặc thử nghiệm: `python scripts/snapshot-bot.py versions/v1/experiments/<tên> --note "..."` (bundle `src/` hiện tại, ghi commit vào `info.txt`).
- Thử nghiệm thắng rõ thì submit; nếu tốt hơn version hiện tại trên Legend thì thành version mới: tạo `versions/vN+1/` (chép `bot.rs`, viết `info.txt`), gắn tag `vN+1`, và các thử nghiệm sau đặt trong thư mục của version mới.
- Thử nghiệm bị loại thì xoá code khỏi `src/` (kết quả vẫn ở `versions/vN/experiments/`, code cũ trong lịch sử git). Đã xoá ngày 2026-11-27: `waste`, `fresh_odds`, `reuse`/`reuse_keep`, `nearest`/`radius`/`far_rollout`, `opp_trees`, `trap_near` (`trap_check.rs`), `plan_*` (`opening.rs`), `chain`; các số liệu ở mục 7/7a về chúng chỉ còn là lịch sử.
- `src/` vẫn là mã nguồn chính (luôn trên nền version mới nhất); tính năng thử nghiệm để tắt mặc định cho đến khi thành version.
