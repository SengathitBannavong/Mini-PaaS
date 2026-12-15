# Bench spec: วิธีทดสอบ M5 ให้น่าเชื่อถือ

แนวทางทดสอบที่ปรับจาก Twelve-Dollar Server Challenge (เครื่องจำกัดตายตัว, จำลองผู้ใช้จริง, คะแนน = โหลดสูงสุดที่ยังผ่านเกณฑ์) ให้เข้ากับการวัดการสลับเวอร์ชันของ Mini PaaS

เครื่องอ้างอิง: Ryzen 7 6800HS (8 core / 16 thread), RAM 14 GB, Fedora 43

## 1. วิธีทดสอบ เรียงตามความคุ้มค่า

| อันดับ | วิธี | แรงที่ใช้ | ได้อะไร |
|---|---|---|---|
| **1** | **ผูก core + จำกัด CPU/RAM** ให้ทุกระบบเท่ากัน | ต่ำ (แก้สคริปต์) | ตัวเลขน่าเชื่อถือ เป็นพื้นฐานของทุกข้อที่เหลือ |
| **2** | **Negative control** (`drain=none`) | ต่ำ | พิสูจน์ว่าการทดลองจับ failed ได้จริง |
| **3** | **สลับซ้ำทุก 10 วินาที** (v1↔v2 ตลอด 5 นาที) | ต่ำ | ได้ ~30 ครั้งต่อรอบแทน 1 ครั้ง ข้อมูลพอทำสถิติ |
| **4** | **ไล่ rate หาจุดพัง** (500 → 1k → 2k → 4k …) | ปานกลาง | ได้ตัวเลขที่ต่างกันระหว่างระบบ ไม่ใช่ 0 = 0 |
| **5** | **วัด route-effective ให้ยุติธรรม** (Nginx ทำขั้นตอนเท่ากัน หรือแยกเวลาเป็นช่วง pull / start / ready / switch) | ปานกลาง | ตรงกับนิยามใน `docs/concepts/glossary.md` |
| **6** | **ผู้ใช้ถือ keep-alive ค้าง** ด้วย k6 | ปานกลาง | น่าจะเป็นข้อค้นพบที่ดีที่สุด (Nginx reload กับ connection ค้าง) |
| **7** | **Scenario พิเศษ**: request ยาว 35 วินาที, POST, image พัง | ปานกลาง | หัวข้ออภิปรายในรายงาน |
| **8** | **ชุดทดสอบความถูกต้อง** รันกับทุกระบบ | ปานกลาง | พิสูจน์ว่าทุกระบบทำงานเหมือนกันก่อนเทียบความเร็ว |
| **9** | **เก็บข้อมูลเพิ่ม**: CPU ต่อ request (`pidstat`), จำนวน connection (`ss -s`), กราฟ scatter | ต่ำ–ปานกลาง | กราฟสำหรับรายงาน |
| **10** | **kill router ระหว่าง drain** แล้วเปิดใหม่ | ปานกลาง | ทดสอบ `recover()` (ไม่ใช่แกนของ M5) |

### Scenario

| # | Scenario | คาดว่าจะพิสูจน์อะไร |
|---|---|---|
| S0 | ไม่สลับเลย (baseline) | overhead ของ router เอง |
| S1 | สลับปกติ | กรณีพื้นฐาน |
| S2 | `drain=none` (negative control) — ใน `bench.sh` คือ system `mine-none` + scenario `s1` | การทดลองจับ failed ได้จริง ต้องเห็น > 0 |
| S3 | request ยาว 35 วินาที > drain timeout | ระบบไหนตัด request อย่างไร |
| S4 (cut) | keep-alive หลายพัน connection (k6) | ผู้ใช้ทุกคนได้ v2 หลังสลับกี่วินาที |
| S5 (cut) | POST ที่มี body | request ที่ retry ไม่ได้ ห้ามหาย |
| S6 | deploy image ที่พังระหว่างมีโหลด | v1 ต้องไม่สะดุดเลย |
| S7 | สลับซ้ำทุก 10 วินาที ตลอด 5 นาที | ได้ ~30 ครั้งต่อรอบ |
| S8 (cut) | kill router ระหว่าง drain แล้วเปิดใหม่ | `recover()` จาก Docker labels ทำงานถูก |

## 2. ผูก core

CPU `2n` กับ `2n+1` เป็น thread คู่บน core จริงเดียวกัน (ดูด้วย `lscpu -e=CPU,CORE`)

| core จริง | CPU (thread) | ให้ใคร |
|---|---|---|
| 0 | 0, 1 | OS, Docker daemon, desktop (ไม่ต้องแตะ) |
| 1 | **2** (ปล่อย 3 ว่าง) | **ระบบที่ถูกวัด**: router / Nginx / Traefik ทีละตัว |
| 2–3 | 4–7 | test app (container v1, v2) |
| 4–7 | 8–15 | ตัวยิงโหลด (vegeta / k6) |

ปล่อย CPU 3 ว่างไว้ เพราะถ้ามีงานอื่นรันบน thread คู่ ระบบที่ถูกวัดจะถูกแย่งรอบ CPU แบบมองไม่เห็น

## 3. จำกัดทรัพยากร

ทุกระบบที่ถูกวัดได้เท่ากัน: **1 CPU, 2 GB** (แบบชาเลนจ์)

```sh
# router: CPU ด้วย taskset, RAM ด้วย systemd scope
systemd-run --user --scope -p MemoryMax=2G \
  taskset -c 2 ../minipaas/target/release/minipaas

# Nginx / Traefik: เท่ากัน
docker run -d --cpuset-cpus=2 --memory=2g --network host ... nginx:1.27

# test app: ให้ core เยอะพอ จะได้ไม่เป็นคอขวดแทน
docker run -d --cpuset-cpus=4-7 --memory=512m ... testapp:v1

# ตัวยิงโหลด
taskset -c 8-15 vegeta attack ...
taskset -c 8-15 k6 run users.js
```

ใช้ `taskset` แทน `-p AllowedCPUs` เพราะ user scope ต้องเปิด cpuset controller ก่อน ส่วน `MemoryMax` ใช้ได้ตรง ๆ บน Fedora

ก่อนวัดทุกครั้ง:

```sh
powerprofilesctl set performance   # และเสียบสายชาร์จ
```

- ปิด browser และแอปอื่น
- รันสลับลำดับระบบ (mine → nginx → traefik → mine …) ไม่รันระบบเดียวติดกัน 10 รอบ เพื่อลดผลจากความร้อน (โน้ตบุ๊ก throttle ได้)

## 4. Backend (test app)

ต่อยอดจาก `minipaas/examples/backend.rs`

| Endpoint | พฤติกรรม | ใช้ใน scenario |
|---|---|---|
| `GET /` | หน่วง 100–200 ms แบบสุ่ม ตอบชื่อเวอร์ชัน | ทุกชุด |
| `GET /?delay=35000` | หน่วงตามที่กำหนด (ms) | S3 |
| `GET /?fail=1` | ตอบ 500 | ทดสอบตัวนับ failed |
| `POST /echo` | ส่ง body กลับ พร้อมชื่อเวอร์ชัน | S5 |
| `GET /health` | ตอบ 200 ทันที ไม่หน่วง | health check |
| image `testapp:broken` | `/health` ตอบ 500 ตลอด | S6 |

- response ทุกตัวต้องมีชื่อเวอร์ชันและ container id เพื่อนับ v1/v2 และ replica ได้
- ตอนนี้ deploy ใช้ `health_path` เป็น `/` ซึ่งหน่วง 100–200 ms ถ้าเปลี่ยนเป็น `/health` เวลา route-effective จะลดลง ต้องตั้งค่าแบบเดียวกันในทุกระบบ

## 5. เครื่องมือจำลองผู้ใช้

| เครื่องมือ | โมเดล | ใช้กับ | สถานะ |
|---|---|---|---|
| **vegeta** | Open model: อัตราคงที่ ไม่รอ response | อันดับ 2, 3, 4, 7 วัด latency และ failed ได้แม่น ไม่มีปัญหา coordinated omission | ✅ `~/.local/bin/vegeta` |
| **k6** | Closed model: ผู้ใช้เสมือนถือ keep-alive + think time | อันดับ 6 (S4) | ❌ ดาวน์โหลด binary จาก GitHub releases ของ grafana/k6 |

ตัวอย่าง `users.js` (ผู้ใช้ 2,000 คนถือ connection ค้าง):

```js
import http from 'k6/http';
import { sleep } from 'k6';

export const options = {
  scenarios: { users: { executor: 'ramping-vus',
    stages: [{ duration: '30s', target: 2000 }, { duration: '120s', target: 2000 }] } },
};

const H = { headers: { Host: 'app.localhost' } };
export default function () {
  http.get('http://127.0.0.1:3000/', H);                 // โหลดหน้า
  sleep(1 + Math.random());                              // think time
  if (Math.random() < 0.1) http.post('http://127.0.0.1:3000/echo', '{"x":1}', H);
}
```

- k6 ใช้ keep-alive เป็นค่าเริ่มต้น ผู้ใช้แต่ละคนจึงถือ connection ของตัวเอง ระหว่างรันให้สลับเวอร์ชัน แล้ววัดว่าผู้ใช้คนสุดท้ายได้ v2 หลังสลับกี่วินาที
- k6 แบบ closed model รอ response ก่อนส่ง request ถัดไป ถ้าระบบช้า k6 จะส่งน้อยลงเอง (coordinated omission) จึงใช้ k6 วัดเรื่อง connection และใช้ vegeta วัด latency และต้องเขียนเหตุผลนี้ในรายงาน

## 6. Limit
ใช้เครื่องเดียว ให้เขียนข้อจำกัดในรายงาน: "ตัวยิงโหลดกับระบบที่ถูกวัดอยู่เครื่องเดียวกัน แยก core ด้วย `taskset`"

## 7. เช็คลิสต์ก่อนบันทึกผลทุกรอบ

- [ ] CPU ของ vegeta/k6 ต่ำกว่า ~70% (ถ้าเกิน = วัดความเร็วของตัวยิง ไม่ใช่ router)
- [ ] rate ที่ยิงได้จริงตรงกับที่ตั้งไว้
- [ ] git ไม่ `-dirty`
- [ ] `manifest.md` บันทึก CPU/RAM, การผูก core, power mode และลำดับการรัน

## 8. หน่วยความจำ (RSS)

คำถาม: ระบบที่ถูกวัดใช้ RAM เท่าไรตอนรับโหลด และตอนสลับเวอร์ชัน

| ค่า | วัดอย่างไร |
|---|---|
| `idle_rss_mb` | RSS รวมของทุก process ในระบบที่ถูกวัด ก่อนเริ่มยิงโหลด (หลัง v1 พร้อมแล้ว) |
| `peak_rss_mb` | ค่าสูงสุดของ RSS รวม ระหว่างยิงโหลด สุ่มอ่านทุก 1 วินาที |

- RSS รวม = ผลรวม `VmRSS` ใน `/proc/<pid>/status` ของทุก pid ใน `cgroup.procs` ของ cgroup ที่ระบบนั้นรันอยู่
  - mine: systemd scope ของ `minipaas` (process เดียว)
  - Nginx: container `bench-nginx` (master + worker; ตอน reload มี worker เก่ากับใหม่พร้อมกัน นับรวมเพราะเป็นต้นทุนจริง)
  - Traefik: container `bench-traefik`
- ใช้ RSS ไม่ใช้ `memory.peak` ของ cgroup เพราะ `memory.peak` รวม page cache ของไฟล์ ซึ่งขึ้นกับว่าอ่านไฟล์อะไรมาก่อน ไม่ใช่หน่วยความจำที่โปรแกรมใช้
- ไม่นับ: container ของแอป (v1/v2 เหมือนกันทุกระบบ) และ Docker daemon (mine และ Traefik ใช้ daemon ทั้งคู่ Nginx ไม่ใช้)
- สุ่มทุก 1 วินาที อาจพลาด spike ที่สั้นกว่า 1 วินาที เป็นข้อจำกัดที่ยอมรับได้
- ชุดที่รัน: `s0` (ไม่สลับ: ต้นทุนของ proxy อย่างเดียว) และ `s7` (สลับ 29 ครั้ง: ดูว่า RAM โตหรือรั่วเมื่อสลับซ้ำ)

ขนาดไฟล์ (บันทึกใน `manifest.md` ไม่ใช่ผลวัด): binary `minipaas` (release, UI ฝังในตัว) เทียบกับ image `nginx:1.27`, `traefik:v3.6.25` ซึ่งรวม OS ฐานไว้ด้วย จึงเทียบกันตรง ๆ ไม่ได้
