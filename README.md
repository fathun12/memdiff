# MemDiff

Aplikasi Windows untuk menemukan perubahan kode di memori game single-player saat sebuah fitur trainer (FLiNG, Wand/WeMod, atau lainnya) dinyalakan. Hasilnya bisa dipakai sebagai bahan untuk membuat trainer sendiri.

MemDiff hanya membaca memori. Ia tidak menulis ke game, tidak menyuntikkan DLL, dan tidak membongkar file trainer.

## Batasan pemakaian

Hanya untuk game single-player atau mode offline. Jangan dipakai pada game online atau multiplayer.

Pemotretan ditolak jika nama modul game atau proses yang sedang berjalan menunjukkan EasyAntiCheat atau BattlEye. Anti-cheat lain tidak dikenali, jadi tanggung jawab memilih game tetap ada padamu.

## Kebutuhan

- Windows 64-bit
- Game 64-bit
- Hak Administrator, jika muncul pesan akses ditolak

## Pemasangan

Ekstrak zip ke folder yang bisa ditulisi, lalu jalankan `memdiff.exe`. Pengaturan dan hasil ekspor disimpan di folder yang sama.

## Cara pakai

1. Jalankan game dan masuk ke gameplay. Jangan buka FLiNG, atau jangan tekan Play di Wand dulu.
2. Di halaman **Proses**, pilih game. Modul bawaan adalah exe utama. Pilih modul lain jika kodenya ada di sana, misalnya `GameAssembly.dll`.
3. Di halaman **Potret**, tekan **Potret A**.
4. Pasang trainer dengan semua fitur mati, lalu tekan **Potret B**.
5. Isi nama fitur, nyalakan satu fitur, picu efeknya di game, lalu tekan **Potret C**.
6. Buka halaman **Hasil**.

Untuk fitur berikutnya, matikan fitur sebelumnya, ambil Potret B lagi, lalu ulangi langkah 5.

Ketiga potret harus berasal dari sesi game yang sama. Jika game di-restart, pilih ulang prosesnya dan mulai dari Potret A.

Daftar fitur tidak terhapus saat ganti proses atau mengulang Potret A. Tekan **Bersihkan fitur** sebelum mengerjakan game lain.

## Hotkey

| Aksi | Bawaan |
|---|---|
| Potret A | Ctrl+Alt+F1 |
| Potret B | Ctrl+Alt+F2 |
| Potret C | Ctrl+Alt+F3 |

Kombinasinya bisa diubah di halaman **Pengaturan**. Bahasa Indonesia dan Inggris juga dipilih di sana.

## Membaca hasil

Tab **Fitur** berisi perubahan dari B ke C. Tab **Persiapan** berisi perubahan dari A ke B.

Byte yang berubah dengan jarak maksimal 8 byte digabung menjadi satu entri.

| Isi | Arti |
|---|---|
| `NOP` | Instruksi diganti dengan `90` |
| `E9` atau `FF 25` | Lompatan, biasanya sebuah hook. Alamat tujuan dan kodenya ikut ditampilkan |
| `Patch` | Perubahan byte lain |
| `AOB +n` | Pola byte asli. Titik perubahan ada `n` byte setelah awal pola |
| `*` | Area yang juga berubah saat persiapan |

AOB dibuat dari Potret A, dimulai di batas instruksi, dan unik di modul pada saat dipotret. Jika tidak bisa dibuat unik dalam 64 byte, AOB tidak ditampilkan.

Tabel memotong deretan byte yang panjang. Gunakan **Salin** (Markdown) atau **Ekspor** (JSON dan Markdown, ke folder `exports`) untuk isi lengkapnya.

## Yang tidak bisa dideteksi

- Fitur yang hanya mengubah data, seperti menulis nilai atau saklar.
- Kode JIT pada game Unity Mono atau .NET.

Jika Potret C tidak menemukan perubahan, hook mungkin sudah dipasang saat persiapan. Periksa tab **Persiapan**.

## Teruji

Potret, diff, AOB, dan pembacaan hook sudah diuji pada Ghost of Tsushima (PC, offline). AOB tetap ditemukan setelah game di-restart. Game lain belum diuji.

## Build dari sumber

Butuh Rust stable dan MSVC Build Tools beserta Windows SDK.

```powershell
cargo test --workspace
cargo build --release
```

Hasilnya ada di `target\release\memdiff.exe`.

## Lisensi

[![Made with Slint](https://github.com/slint-ui/slint/blob/master/logo/MadeWithSlint-logo-whitebg.png?raw=true)](https://slint.dev)

Antarmuka dibuat dengan Slint di bawah Slint Royalty-free License 2.0. Kode MemDiff sendiri belum diberi lisensi terbuka.