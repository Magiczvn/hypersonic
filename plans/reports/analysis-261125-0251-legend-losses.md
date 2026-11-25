# Phân tích trận thua — submission 41807015

Dữ liệu: 236 trận xếp hạng (126 Gold, 110 Legend; lên Legend lúc 2026-11-25 01:30 UTC, hiện hạng 447/803).
Log đầy đủ ở `logs/battles/` (log trận đấu có stderr của mình). Mọi trận đều được dựng lại bằng bộ mô phỏng (`replay <log> timeline`), **0 lần lệch**.

## Tổng quan Legend (110 trận, thua 59)

| Số người | Trận | Hạng 1 | Thua | Chết | Sống nhưng ít hộp hơn |
|---|---|---|---|---|---|
| 2 | 41 | 22 | 19 | 7 | 12 |
| 3 | 39 | 20 | 19 | 4 | 15 |
| 4 | 30 | 9 | 21 | 2 | 19 |

→ **78% trận thua là sống đến cuối nhưng phá ít hộp hơn.** Chết chỉ chiếm 13/59.

## 1. Thua hộp: tụt lại từ lượt 30–40

Trung bình theo thời gian (mình / đối thủ mạnh nhất trong trận):

| Lượt | Hộp (thua) | Hộp (thắng) | Tầm nổ (thua) | Số bom tối đa (thua) | Bom đã đặt (thua) |
|---|---|---|---|---|---|
| 20 | 2.6 / 2.7 | 2.6 / 2.3 | 3.5 / 3.4 | 1.5 / 1.5 | 3.1 / 2.8 |
| 40 | 6.7 / 8.1 | 6.7 / 7.2 | 4.8 / 4.4 | 2.9 / 2.6 | 8.1 / 6.1 |
| 60 | 10.9 / 13.4 | 12.0 / 12.1 | 6.5 / 5.7 | 4.4 / 3.7 | 14.2 / 10.5 |
| 100 | 16.7 / 20.7 | 20.3 / 17.9 | 8.8 / 7.1 | 6.9 / 5.9 | 24.1 / 18.3 |

- Mình luôn có **nhiều vật phẩm hơn** (tầm nổ, số bom) và **đặt nhiều bom hơn**, nhưng phá ít hộp hơn.
- Trận thắng: ngang nhau đến lượt 60 rồi vượt lên nhờ vật phẩm. Trận thua: hết hộp trước khi vật phẩm kịp sinh lời.
- Bản đồ ít hộp thì thua nhiều hơn (30–49 hộp: thắng 37%, 50–69 hộp: thắng 55%).

## 2. Bom lãng phí

Hộp "mới" = hộp trong tầm nổ lúc đặt bom mà chưa quả bom nào trên bản đồ nhắm tới.

| | Bom đặt/trận | Hộp mới/bom | Bom không có hộp mới |
|---|---|---|---|
| Mình (trận thua) | 23.3 | 0.60 | **55%** |
| Đối thủ (trận thua) | 15.3 | 1.18 | 23% |
| Mình (trận thắng) | 27.2 | 0.67 | 49% |
| Đối thủ (trận thắng) | 14.3 | 1.15 | 22% |

→ **Hơn một nửa số bom của mình không nhắm hộp mới nào.** Đầu trận chỉ có 1–2 bom, mỗi quả bom phí là 8 lượt không phá được hộp; lửa của chúng còn làm hẹp đường đi. Phần thưởng của search không phạt quả bom vô ích, nên đặt hay không đặt gần như ngang nhau và nhiễu UCB chọn "đặt".

## 3. Chết (13 trận Legend)

- **8 trận cùng chết với đối thủ** trong cùng lượt (2 người: xếp theo hộp, mình ít hơn). Đây là lỗi đã biết: hai hình phạt chết triệt tiêu nhau, bot chấp nhận đổi mạng.
- **5 trận chết một mình.** Giá trị nước tốt nhất giảm dần trong 5–8 lượt (≈0 → −1.3): bot bị dồn chậm, không thoát kịp. Ví dụ 928624475: bot tự xếp 7 quả bom thành một cột (6,3)…(6,8) rồi đứng trong đó; quả bom đầu nổ dây chuyền cả cột.

## Đề xuất (theo thứ tự lợi ích dự kiến)

1. **Phạt bom vô ích**: trừ một lượng nhỏ khi đặt bom không có hộp mới (nhất là khi còn ít bom), hoặc chặn đặt bom như vậy ở gốc trừ khi nhắm đối thủ.
2. **Giảm `item` (1.5) xuống 0.5–1.0** ở đầu trận: so với đối thủ Legend, mình đang đầu tư vật phẩm quá tay. Arena tự đấu không thấy được điều này, cần thử bằng trận test với người chơi Legend.
3. **Cùng chết**: tính chết như thua khi hộp mình không hơn đối thủ.

Arena tự đấu không phản ánh lối chơi đua hộp của Legend; nên kiểm chứng bằng trận test với các đối thủ đã thắng mình (Jinxey, RayTsang, tekitouk, tokwang_tofu, migorec).

## Câu hỏi còn mở
- Bom "không có hộp mới" có bao nhiêu là bom tấn công đối thủ có chủ đích? Chưa tách được.
