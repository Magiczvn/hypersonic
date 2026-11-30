# Bộ khung dùng lại cho contest CodinGame

Tài liệu này rút từ dự án Hypersonic (Rust, Smitsimax, hạng Legend 308/811). Nó tách phần dùng lại được cho mọi game bot của CodinGame khỏi phần riêng của Hypersonic, rồi nêu thứ tự dựng khi bắt đầu một contest mới.

Mỗi game mới chỉ phải viết lại khoảng 30% code: luật chơi, đọc input, hàm thưởng, sinh bản đồ. 70% còn lại (search, arena, tuning, đọc log, viewer, quy trình phiên bản) dùng lại được.

---

## 1. Bài học quyết định thiết kế

| Bài học (Hypersonic) | Hệ quả cho bộ khung |
|---|---|
| Simulator khớp referee (0 desync) là điều kiện cho mọi thứ khác | Kiểm tra đồng bộ (`sync_check`) có ngay từ ngày đầu, trước cả search |
| Arena tự đấu có mức nhiễu nền khoảng ±0.04 hạng TB. Hai bot giống hệt nhau vẫn đo ra +0.043 | Mỗi lần dựng arena phải đo mức nền (A đấu A) trước khi tin bất kỳ kết quả nào |
| Kết quả tốt nhất trong GA hay arena thường biến mất khi chạy seed mới (+0.066 còn +0.030, `quad` còn −0.006) | Luôn có bước `--validate` trên seed mới, tách khỏi seed dùng để tuning |
| Arena tự đấu không chấm được những ý về đối thủ thật. `contest` chỉ +0.06 trong arena nhưng là bước nhảy thật trên Legend | Phải có công cụ đo offline trên log Legend (benchmark dự đoán), không chỉ arena |
| Hạng Legend dao động nhiều, và trượt dần trong lúc chấm (294 ở 71% thành 308 ở 100%) | So các bản bằng tỉ lệ thắng / hạng TB / tỉ lệ chết theo số người chơi, lúc chấm xong 100% |
| Thử nghiệm bị loại cũng có giá trị: cho biết đừng thử lại cái gì | Mỗi thử nghiệm có `info.txt` ghi lý do, số liệu, kết luận và commit cuối còn code |
| Timeout ở 75–85 ms trên máy CodinGame dù giới hạn là 100 ms | Ngân sách thời gian là hằng số cấu hình được, có biên an toàn, đo timeout trong log |

---

## 2. Kiến trúc

```
contest-repo/
├── src/
│   ├── engine/              # GENERIC: dùng lại nguyên
│   │   ├── search.rs        #   MCTS/Smitsimax: cây mỗi người chơi, Budget, set_me
│   │   ├── search_tree.rs   #   node pool, UCB, root_stats, reroot
│   │   ├── rng.rs           #   xorshift, pick bit
│   │   ├── config.rs        #   SearchConfig chung + key=value parser + check()
│   │   └── profiles.rs      #   chọn config theo pha (vd. duel/crowd)
│   ├── game/                # GAME-SPECIFIC: viết lại mỗi contest
│   │   ├── state.rs         #   State, step(), legal_mask(), luật
│   │   ├── input.rs         #   đọc stdin của referee -> State
│   │   ├── reward.rs        #   Tally: thưởng, phạt, giá trị lá
│   │   ├── rollout.rs       #   policy rollout
│   │   └── sync_check.rs    #   so State dự đoán với input lượt sau
│   ├── frame_json.rs        # GAME-SPECIFIC nhỏ: State -> frame JSON cho viewer
│   ├── main.rs              # vòng lặp bot: đọc, search, in, ngân sách thời gian
│   └── bin/
│       ├── arena/           # GENERIC khung + map_gen game-specific
│       ├── replay/          # GENERIC khung + game_log parser game-specific
│       └── play/            # GENERIC: người đấu bot theo lượt
├── scripts/                 # GENERIC (đổi tên game qua config)
├── viewer/                  # GENERIC khung + sprites/blast game-specific
├── versions/vN/experiments/ # quy trình phiên bản
├── plans/, docs/
└── logs/                    # gitignore: battle logs, kết quả arena/GA
```

### Ranh giới generic / game-specific

Engine chỉ nói chuyện với game qua một trait. Hypersonic hiện dùng trực tiếp `State`; khi tách khung thì đóng gói lại:

```rust
pub trait Game: Clone {
    const MAX_PLAYERS: usize;
    const ACTIONS: usize;               // số slot hành động (Hypersonic: 10)
    fn players(&self) -> usize;
    fn alive(&self, p: usize) -> bool;
    fn legal_mask(&self, p: usize) -> u32;
    fn step(&mut self, actions: &[usize]) -> StepEvents; // điểm, loại người, vật phẩm
    fn is_over(&self) -> bool;
}

pub trait Evaluator<G: Game> {
    fn on_step(&mut self, cfg: &SearchConfig, g: &G, ev: &StepEvents, round: usize);
    fn leaf(&mut self, cfg: &SearchConfig, g: G);
    fn rewards(&self, cfg: &SearchConfig, in_game: &[bool]) -> Vec<f32>;
}

pub trait RolloutPolicy<G: Game> {
    fn action(&self, g: &G, p: usize, rng: &mut Rng) -> usize;
}
```

**Đánh đổi:** dùng generic và monomorphize thì không tốn tốc độ, nhưng code khó đọc hơn. Dùng `dyn` thì tốn khoảng 5–10% số lượt lặp, mà lượt lặp chính là thứ quyết định sức mạnh bot. → Chọn generic. Không viết thêm lớp trừu tượng nào chưa có game thứ hai cần đến (YAGNI). Trait trên chỉ chốt khi port sang contest thứ hai.

**Giới hạn của CodinGame:** chỉ nộp được 1 file nguồn, tối đa 100 000 ký tự (Hypersonic: 89 100 trước khi thu gọn, 45 100 sau), và rustc trên CodinGame cũ hơn bản trên máy. Vì vậy:
- `bundle-rust.py` gộp `src/` thành một file, bỏ mọi comment (cả doc comment) và thu khoảng trắng ngoài literal, rồi báo lỗi nếu vượt giới hạn ký tự. `--plain` giữ nguyên comment để dễ đọc. Đã kiểm tra: LLVM IR của hai bản (`-Zlocation-detail=none`) trùng nhau, chỉ khác `!srcloc`;
- tránh API mới như `is_none_or` hay `is_multiple_of`, và ghi chú lý do ngay tại chỗ;
- không dùng crate ngoài, kể cả serde (frame JSON tự viết).

---

## 3. Các thành phần

### 3.1 Bot runtime (`main.rs`)
- Đo thời gian từ lúc đọc xong dòng input đầu tiên của lượt, không phải từ lúc bắt đầu xử lý.
- Ngân sách là hằng số: lượt đầu 900/1000 ms, các lượt sau 65/100 ms. Biên an toàn rộng vì máy CodinGame có lúc chậm bất thường.
- In ra stderr một dòng ngắn: số lượt lặp, thời gian, tỉ lệ đoán đúng nước đi đối thủ, số lần desync. Battle log không có stderr, nên muốn đánh dấu sự kiện thì nhét marker vào stdout (phần message của lệnh).
- `sync_check`: so `State` tự mô phỏng với input lượt sau. Desync phải bằng 0 trước khi tin vào search.

### 3.2 Search engine (generic)
- Smitsimax: mỗi người chơi một cây, UCB1, rollout khi ra khỏi cây, mỗi người lan ngược phần thưởng của chính mình.
- `Budget::Until(Instant)` cho bot thật, `Budget::Iterations(n)` cho arena, replay và benchmark (lặp lại được, không phụ thuộc tải máy).
- `set_me(p)`: các tuỳ chọn chỉ áp cho đối thủ (`opp_noise`) hay chỉ cho mình.
- `root_stats(p)`: dùng cho replay, benchmark và viewer.
- **Mặc định tắt:** mọi tính năng mới là một khóa config, mặc định tắt. Khi tắt, kết quả phải giống hệt bản trước với cùng seed. Kiểm bằng replay một lượt cố định.

### 3.3 Config và profile
- `SearchConfig` là struct phẳng `Copy`. Mỗi trường có doc comment ghi lý do và thử nghiệm đã đặt giá trị đó.
- Có parser `key=value,key=value`, với tiền tố theo profile (`duel.` cho 2 người còn sống, `trio.` cho 3, `quad.` cho 4, và `crowd.` đặt cho cả trio lẫn quad), và `check()` kiểm khoảng giá trị.
- Arena, replay, GA và benchmark dùng chung parser này qua `--cfg`.

### 3.4 Arena (`bin/arena`)
- Bot A đấu bot B bằng simulator, chạy song song nhiều luồng. Mỗi bản đồ đánh 2 lần, đổi chỗ ngồi giữa hai lần. Ván 4 người xếp xen kẽ A, B, A, B.
- `map_gen` (game-specific): bản đồ ngẫu nhiên giống bản đồ thật, có seed.
- Ngân sách đo bằng `--ms` (đồng hồ thật, phạt bản chạy chậm) hoặc `--iters`.
- `--threads`: mặc định 4 để máy vẫn dùng được (`ga-tune.py` cũng vậy); tăng lên khi chạy không người trông.
- `arena-diff.py` tóm tắt: mức tăng hạng TB của B, số thắng, số chết mỗi ghế.
- **Bắt buộc:** đo mức nền A đấu A trên cùng seed (`arena --b same`), trước khi diễn giải bất kỳ kết quả nào.
- **Gauntlet** (`bin/gauntlet`, `scripts/gauntlet.py`): ứng viên đấu với các bản đã submit, mỗi bản chạy code của nó dưới dạng tiến trình riêng, simulator làm referee qua giao thức CodinGame. Giảm lệch tự đấu (đối thủ không đi theo đúng mô hình của mình). Chậm hơn arena (đồng hồ thật, khoảng 9 s một ván 2 người); so ứng viên với bản tốt nhất của pool trên cùng seed. Kiểm tra giao thức: `--logs <dir>` lưu stderr của bot, phải thấy `desyncs=0`.

### 3.5 Tuning (`scripts/ga-tune.py`)
- GA trên `SearchConfig`, cho từng profile, giới hạn gene bằng `--genes`, có `state.json` để chạy tiếp khi bị ngắt.
- Cá thể đầu tiên là cấu hình hiện tại, đóng vai mốc so sánh.
- `--validate "spec" --seeds 5` chạy trên seed mới (900000+), tách hẳn khỏi seed đã dùng để tuning.

### 3.6 CodinGame API (`scripts/codingame-cli.py`)
- Lệnh: `test`, `submit`, `progress`, `opponents`, `statement`, `battles <sub>` (tải log trận xếp hạng vào `logs/battles/<sub>/`, bỏ qua log đã có), `stats <sub>...` (bảng theo số người chơi, `scripts/battle_stats.py`), `follow [--compare <sub>...]` (theo dõi tới 100% vào `logs/follow-<sub>.txt`, rồi tải trận và in bảng so sánh). `--puzzle` chọn game. Token đọc từ `~/.config/codingame/token`, không bao giờ in ra.
- `battle_stats.dead()` là chỗ duy nhất phụ thuộc game (cách Hypersonic mã hoá điểm của người còn sống).
- Tôn trọng giới hạn của API: 429 thì chờ `Retry-After`, 409 nghĩa là test game đang chạy, và dùng `wait=30` thay cho poll liên tục.

### 3.7 Đọc log (`bin/replay`)
| Chế độ | Việc |
|---|---|
| `<log> <turn>` | Dựng lại trạng thái, in bàn cờ, chạy search, in lượt thăm và giá trị từng nước, dự đoán nước đi đối thủ |
| `<log> timeline` | Diễn biến và thống kê thói quen (vd. số hộp mỗi quả bom) |
| `<log> doom` | Tìm lượt cuối còn đường thoát trước khi chết, và phân loại kiểu chết |
| `<log> json` | Xuất frame cho viewer |
| `<dir> predict` | Benchmark dự đoán đối thủ trên log Legend: log-p, cal log-p, tỉ lệ đoán đúng |

`game_log.rs` là phần game-specific: đọc `MAP` ở lượt đầu (bot tự dump ra stderr) và tóm tắt từng lượt của referee.

### 3.8 Benchmark dự đoán (`replay predict`)
- Đo trên đối thủ thật, không cần submit. Đây là thước đo duy nhất không bị lệch vì tự đấu.
- Thước đo: log-p của nước đi thật dưới tỉ lệ lượt thăm ở gốc cây đối thủ, **cal log-p** (trộn với phân bố đều theo tỉ lệ tốt nhất, để không bị ảnh hưởng bởi độ tập trung), và tỉ lệ đoán đúng. Luôn so với mốc đoán đều.
- Seed tính từ mã trận và số lượt, nên kết quả giống nhau dù chạy bao nhiêu luồng.

### 3.9 Viewer (`viewer/` + `scripts/replay-server.py`)
- Trình duyệt log với bộ lọc, phát lại có hoạt cảnh, mốc lượt chết, biểu đồ điểm theo lượt.
- **"Bot search at this turn":** chạy search bằng đúng phiên bản đã chơi trận đó. Tra submission trong `versions/**/info.txt`, dựng `replay` của commit đó vào `target-versions/<commit>/`.
- **"Play vs bot":** người đấu bot theo lượt qua binary `play`, mỗi ván một tiến trình.
- Phần game-specific: `replay-sprites.js` (hình vẽ), `replay-blast.js` (luật vẽ vùng nổ), `frame_json.rs`. Phần còn lại dùng nguyên.
- Server chỉ nghe ở 127.0.0.1, giới hạn kích thước body, giữ đường dẫn trong `logs/`, và gửi `Cache-Control: no-cache`.

---

## 4. Quy trình phiên bản và thử nghiệm

```
versions/
  vN/
    bot.rs        # file đã submit (bundle)
    info.txt      # submission, tag, thay đổi so với v(N-1), kết quả Legend theo số người chơi
    experiments/<tên>/
      info.txt    # lý do, kết quả arena/validate/benchmark, submission, kết luận, commit cuối còn code
      bot.rs      # chỉ khi đã submit
```

1. **Ý tưởng:** viết lý do vào `info.txt`, có số liệu Legend làm căn cứ.
2. **Code:** thêm khóa config, mặc định tắt. Thêm test. Kiểm bằng replay rằng kết quả giống bản trước. Commit `feat: ... (experiment)`.
3. **Đo offline:** benchmark nếu ý tưởng liên quan đối thủ. Arena 3 seed, chạy ở mức không ăn hết CPU. Nếu có tín hiệu thì `--validate` trên 5 seed mới.
4. **Người dùng quyết định** submit hay bỏ. Không tự quyết.
5. **Submit:** chạy `snapshot-bot.py`, theo dõi tới 100%, rồi so theo số người chơi.
6. **Nếu thắng:** tạo `vN+1` (thư mục, tag ở commit code, cập nhật memory).
7. **Nếu bị loại:** commit bản có code, `revert:`, rồi ghi vào `info.txt` commit cuối còn code.

Commit theo chuẩn conventional, không nhắc tới AI. Không bao giờ commit token.

---

## 5. Thứ tự dựng cho contest mới

| Ngày | Việc | Xong khi |
|---|---|---|
| 0 | Đọc luật (`statement`) và stub. Tạo repo từ khung, đặt tên game trong config script | Bot rỗng chạy được qua `codingame-cli.py test` |
| 0–1 | `State` + `step` + `input.rs` + `sync_check`. Bot dump trạng thái lượt đầu ra stderr | Desync bằng 0 trên vài chục test game |
| 1 | Bot tham lam đơn giản (lấy điểm gần nhất), submit để có mốc và lên league | Có hạng |
| 1–2 | `game_log.rs` + `replay <log> <turn>` + `json` + sprites viewer | Xem lại được mọi trận đã đấu |
| 2–3 | Gắn engine search, viết reward/leaf/rollout cho game | Thắng bot tham lam trong arena |
| 3 | `map_gen` + arena + đo mức nền A đấu A | Biết ngưỡng nhiễu |
| 3–4 | GA, validate, quy trình `versions/` | v1 trên Legend |
| 4+ | Benchmark dự đoán, chẩn đoán qua `doom`/`timeline`, các vòng thử nghiệm | — |

Khi luật đổi giữa các league (đọc lại statement sau mỗi lần thăng hạng), chỉ phần `game/` phải đổi.

---

## 6. Việc cần làm để tách khung khỏi Hypersonic

| # | Việc | Công sức | Ưu tiên |
|---|---|---|---|
| 1 | ~~Lệnh `battles`, `stats`, `follow` trong `codingame-cli.py`, tên game qua `--puzzle`~~ | xong | — |
| 2 | Tách thư mục `engine/` và `game/` | 2–3 giờ | Cao |
| 3 | Định nghĩa trait `Game`/`Evaluator`/`RolloutPolicy`. Chỉ chốt khi port game thứ hai | 3–4 giờ | Trung bình |
| 4 | Viewer: tách phần chung (`replay-board`, `-chart`, `-search`, `-browser`, `play`) khỏi phần riêng (`-sprites`, `-blast`) | 1–2 giờ | Trung bình |
| 5 | ~~Arena mặc định `--threads 4`, `--b same` đo mức nền A đấu A~~ | xong | — |
| 6 | Template repo, kèm README "ngày 0" theo mục 5 | 1 giờ | Sau 1–5 |
| 7 | ~~Gauntlet: ứng viên đấu các bản cũ qua giao thức~~ | xong | — |

**Rủi ro:**
- Tách khung khi mới có một game dễ làm sai ranh giới. Nên làm mục 1 và 5 ngay, còn 2–4 làm khi có contest thật thứ hai để kiểm chứng.
- Rust phù hợp vì cần tốc độ để search nhiều lượt lặp. Một số contest cấm Rust hoặc hợp ngôn ngữ khác hơn. Khi đó chỉ viết lại bot; tooling Python, viewer và quy trình vẫn dùng lại được, miễn binary `replay`/`arena` đọc được log của game đó.

---

## 7. CodinGame Game Engine (SDK chính thức)

`github.com/CodinGame/codingame-game-engine` là bộ SDK **để viết game** (referee + viewer) cho CodinGame, viết bằng Java/Maven, giấy phép CC BY-NC 4.0. Nó không phải engine để viết bot, nên không thay được `engine/` của khung. Dù vậy có ba chỗ dùng được:

| Dùng vào | Cách | Giá trị | Giới hạn |
|---|---|---|---|
| **Luật chuẩn để viết simulator** | Đọc mã referee của game (`Referee.java`, `Game.java`, `GridMaker.java`) rồi port sang Rust | Rất cao: không phải đoán luật từ statement | Chỉ có với game đã công bố mã nguồn |
| **Kiểm tra simulator và bản bundle** | `MultiplayerGameRunner.addAgent("bot.exe")` rồi `simulate()`, trả về điểm, tooltip, lỗi | Phát hiện lệch luật, lỗi giao thức stdin/stdout, timeout, trước khi submit | Chậm (JVM, mỗi bot một tiến trình): vài trăm ván, không dùng cho GA |
| **Bản đồ và boss chính thức** | `GridMaker`/`config.ini` cho bản đồ thật. `config/Boss.py` là boss của league | `map_gen` đúng phân bố thật, và có thêm đối thủ khác bot của mình cho arena (giảm lệch do tự đấu) | Boss chỉ là đối thủ yếu theo từng league |

**Có mã nguồn referee:** Fall Challenge 2020 đến Winter Challenge 2026 (Exotec), các Spring Challenge, Legends of Code and Magic, Code4Life, Coders of the Caribbean, Ghost in the Cell, Mean Max, Wondev Woman... **Không có Hypersonic** (game năm 2016, trước khi có SDK). Vì vậy simulator Hypersonic ở đây tự viết và kiểm bằng `sync_check`.

**Hệ quả cho khung:**
- **Contest đang diễn ra:** mã referee thường chỉ được công bố sau khi contest kết thúc. Vẫn phải tự viết simulator theo statement và `sync_check`. SDK chỉ giúp được phần viewer/cấu hình đã có trong `game-skeleton`, không đáng dùng.
- **Puzzle bot cố định (sau contest):** clone repo của game, port luật từ `Referee.java`, rồi thêm `tools/official-runner/` (một project Maven nhỏ, gọi `MultiplayerGameRunner` với `bot.exe` và boss). Dùng nó để:
  1. so kết quả simulator Rust với referee chính thức trên cùng seed;
  2. chạy thử bản bundle trước khi submit (lỗi giao thức, timeout).
- **Arena nhanh vẫn là arena Rust trong cùng tiến trình** (hàng nghìn ván mỗi phút). Runner Java chỉ dùng để kiểm tra.
- **Cần cài:** JDK 8+ và Maven. Máy này hiện chưa có.
- **Giấy phép:** CC BY-NC 4.0, chỉ dùng phi thương mại. Dùng cá nhân để luyện bot thì được. Không chép mã referee vào repo công khai mà không ghi nguồn.

## Câu hỏi còn mở
- Có tách khung thành repo template riêng, hay giữ trong repo này dưới dạng thư mục `framework/`?
- Viewer chung cho mọi game: có đáng làm một bộ vẽ theo cấu hình (lưới, sprite theo ký tự), hay mỗi game tự viết sprites?
