# Builds crates/rgb-app/assets/minimal-rgb.ico from the logo photo (a light metal fan on black).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\gen_logo_icon.ps1
#
# The black background is removed by using each pixel's brightness as its opacity, so the art
# keeps its own soft edges and there is no square behind it. Every frame is averaged straight
# down from the 1024 px photo. Frames up to 64 px hold the fan alone, because the thin swooshes
# around it do not survive at those sizes; the 128 and 256 px frames hold the whole picture.
# The numbers in the "Geometry" block are mirrored in crates/rgb-app/src/ui/aa.rs.
param(
    [string]$Source = (Join-Path $PSScriptRoot '..\crates\rgb-app\assets\logo-source.jpg'),
    [string]$Out = (Join-Path $PSScriptRoot '..\crates\rgb-app\assets\minimal-rgb.ico'),
    # Optional folder for one PNG per frame, to look at them.
    [string]$FramesDir = ''
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.IO.Compression;
using System.Runtime.InteropServices;

public static class LogoIcon {
    // ---- Geometry (source pixels of the 1024 px photo) ------------------------------------
    // Centre of the fan hub, and half the side of the square that holds the whole picture.
    const float HubX = 512f, HubY = 485f, Half = 428f;
    // The fan alone, as shares of the square's side measured from the hub: fully kept inside
    // FanInner, gone outside FanOuter (the gap between the blade tips and the nearest swoosh),
    // in a frame that reaches FanCrop.
    const float FanInner = 66f / 256f, FanOuter = 69.5f / 256f, FanCrop = 70f / 256f;
    // Brightness at or below this is background.
    const float Black = 4f / 255f;
    // A pixel is fully opaque once it is brighter than 1/Solid; darker ones fade out. Over black
    // the result is the photo itself; over white the darker metal still shows.
    const float Solid = 16f;
    // Two small glints float well away from the rest and would only read as specks: x, y, radius.
    static readonly float[][] Glints = { new float[] { 330f, 90f, 58f }, new float[] { 67f, 424f, 48f } };
    const float GlintFeather = 8f;
    static readonly int[] FanSizes = { 16, 20, 24, 30, 32, 40, 48, 64 };
    static readonly int[] FullSizes = { 128, 256 };

    static float Smooth(float e0, float e1, float x) {
        float t = Math.Max(0f, Math.Min(1f, (x - e0) / (e1 - e0)));
        return t * t * (3f - 2f * t);
    }

    static float[] LoadBrightness(string path, out int w, out int h) {
        using (var bmp = new Bitmap(path)) {
            w = bmp.Width; h = bmp.Height;
            var data = bmp.LockBits(new Rectangle(0, 0, w, h), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            var raw = new byte[w * h * 4];
            Marshal.Copy(data.Scan0, raw, 0, raw.Length);
            bmp.UnlockBits(data);
            var lum = new float[w * h];
            for (int i = 0; i < lum.Length; i++) {
                float v = (0.2126f * raw[i * 4 + 2] + 0.7152f * raw[i * 4 + 1] + 0.0722f * raw[i * 4]) / 255f;
                v = Math.Max(0f, (v - Black) / (1f - Black));
                int x = i % w, y = i / w;
                foreach (var g in Glints) {
                    float d = (float)Math.Sqrt((x - g[0]) * (x - g[0]) + (y - g[1]) * (y - g[1]));
                    v *= Smooth(g[2], g[2] + GlintFeather, d);
                }
                lum[i] = v;
            }
            return lum;
        }
    }

    // Average the square of half-side `half` around the hub down to n x n.
    static float[] Shrink(float[] src, int w, int h, float half, int n) {
        var dst = new float[n * n];
        double step = 2.0 * half / n;
        for (int y = 0; y < n; y++) {
            double y0 = HubY - half + y * step, y1 = y0 + step;
            for (int x = 0; x < n; x++) {
                double x0 = HubX - half + x * step, x1 = x0 + step;
                double sum = 0, area = 0;
                for (int sy = (int)Math.Floor(y0); sy < Math.Ceiling(y1); sy++) {
                    double wy = Math.Min(y1, sy + 1) - Math.Max(y0, sy);
                    if (wy <= 0) continue;
                    for (int sx = (int)Math.Floor(x0); sx < Math.Ceiling(x1); sx++) {
                        double wx = Math.Min(x1, sx + 1) - Math.Max(x0, sx);
                        if (wx <= 0) continue;
                        if (sx >= 0 && sy >= 0 && sx < w && sy < h) sum += src[sy * w + sx] * wx * wy;
                        area += wx * wy;
                    }
                }
                dst[y * n + x] = area > 0 ? (float)(sum / area) : 0f;
            }
        }
        return dst;
    }

    // One frame as straight-alpha RGBA: grey level and opacity per pixel.
    static byte[] Frame(float[] lum, int w, int h, int n, bool fanOnly) {
        var alpha = new float[lum.Length];
        var light = new float[lum.Length];
        float side = 2f * Half;
        for (int i = 0; i < lum.Length; i++) {
            float keep = 1f;
            if (fanOnly) {
                float dx = (i % w) + 0.5f - HubX, dy = (i / w) + 0.5f - HubY;
                keep = 1f - Smooth(FanInner * side, FanOuter * side, (float)Math.Sqrt(dx * dx + dy * dy));
            }
            alpha[i] = Math.Min(1f, Solid * lum[i]) * keep;
            light[i] = lum[i] * keep;
        }
        float half = fanOnly ? FanCrop * side : Half;
        float[] a = Shrink(alpha, w, h, half, n), l = Shrink(light, w, h, half, n);
        var rgba = new byte[n * n * 4];
        for (int i = 0; i < n * n; i++) {
            byte av = (byte)Math.Round(255f * Math.Min(1f, a[i]));
            byte gv = av == 0 ? (byte)0 : (byte)Math.Round(255f * Math.Min(1f, l[i] / a[i]));
            rgba[i * 4] = gv; rgba[i * 4 + 1] = gv; rgba[i * 4 + 2] = gv; rgba[i * 4 + 3] = av;
        }
        return rgba;
    }

    // ---- PNG ------------------------------------------------------------------------------
    static readonly uint[] CrcTable = MakeCrcTable();
    static uint[] MakeCrcTable() {
        var t = new uint[256];
        for (uint i = 0; i < 256; i++) { uint c = i; for (int k = 0; k < 8; k++) c = (c & 1) != 0 ? 0xEDB88320u ^ (c >> 1) : c >> 1; t[i] = c; }
        return t;
    }
    static void Chunk(Stream s, string type, byte[] data) {
        var head = new byte[] { (byte)(data.Length >> 24), (byte)(data.Length >> 16), (byte)(data.Length >> 8), (byte)data.Length };
        s.Write(head, 0, 4);
        var tb = System.Text.Encoding.ASCII.GetBytes(type);
        uint crc = 0xFFFFFFFFu;
        foreach (byte b in tb) crc = CrcTable[(crc ^ b) & 0xFF] ^ (crc >> 8);
        foreach (byte b in data) crc = CrcTable[(crc ^ b) & 0xFF] ^ (crc >> 8);
        crc ^= 0xFFFFFFFFu;
        s.Write(tb, 0, 4); s.Write(data, 0, data.Length);
        s.Write(new byte[] { (byte)(crc >> 24), (byte)(crc >> 16), (byte)(crc >> 8), (byte)crc }, 0, 4);
    }
    static int Paeth(int a, int b, int c) {
        int p = a + b - c, pa = Math.Abs(p - a), pb = Math.Abs(p - b), pc = Math.Abs(p - c);
        return (pa <= pb && pa <= pc) ? a : (pb <= pc ? b : c);
    }
    static byte[] Png(byte[] rgba, int n) {
        int stride = n * 4;
        var raw = new byte[(stride + 1) * n];
        var cand = new byte[5][];
        for (int f = 0; f < 5; f++) cand[f] = new byte[stride];
        for (int y = 0; y < n; y++) {
            long best = long.MaxValue; int pick = 0;
            for (int f = 0; f < 5; f++) {
                long cost = 0;
                for (int x = 0; x < stride; x++) {
                    int cur = rgba[y * stride + x];
                    int left = x >= 4 ? rgba[y * stride + x - 4] : 0;
                    int up = y > 0 ? rgba[(y - 1) * stride + x] : 0;
                    int ul = (x >= 4 && y > 0) ? rgba[(y - 1) * stride + x - 4] : 0;
                    int pred = f == 0 ? 0 : f == 1 ? left : f == 2 ? up : f == 3 ? (left + up) / 2 : Paeth(left, up, ul);
                    byte v = (byte)(cur - pred);
                    cand[f][x] = v;
                    cost += v < 128 ? v : 256 - v;
                }
                if (cost < best) { best = cost; pick = f; }
            }
            raw[y * (stride + 1)] = (byte)pick;
            Buffer.BlockCopy(cand[pick], 0, raw, y * (stride + 1) + 1, stride);
        }
        byte[] packed;
        using (var ms = new MemoryStream()) {
            ms.WriteByte(0x78); ms.WriteByte(0xDA);
            using (var z = new DeflateStream(ms, CompressionLevel.Optimal, true)) z.Write(raw, 0, raw.Length);
            uint s1 = 1, s2 = 0;
            foreach (byte b in raw) { s1 = (s1 + b) % 65521; s2 = (s2 + s1) % 65521; }
            uint adler = (s2 << 16) | s1;
            ms.Write(new byte[] { (byte)(adler >> 24), (byte)(adler >> 16), (byte)(adler >> 8), (byte)adler }, 0, 4);
            packed = ms.ToArray();
        }
        using (var ms = new MemoryStream()) {
            ms.Write(new byte[] { 0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A }, 0, 8);
            Chunk(ms, "IHDR", new byte[] { (byte)(n >> 24), (byte)(n >> 16), (byte)(n >> 8), (byte)n, (byte)(n >> 24), (byte)(n >> 16), (byte)(n >> 8), (byte)n, 8, 6, 0, 0, 0 });
            Chunk(ms, "IDAT", packed);
            Chunk(ms, "IEND", new byte[0]);
            return ms.ToArray();
        }
    }

    public static string Build(string source, string outPath, string framesDir) {
        int w, h;
        float[] lum = LoadBrightness(source, out w, out h);
        if (w != 1024 || h != 1024) throw new Exception("expected a 1024 x 1024 photo, got " + w + " x " + h);
        var sizes = new List<int>(); sizes.AddRange(FanSizes); sizes.AddRange(FullSizes);
        var pngs = new List<byte[]>();
        var log = new System.Text.StringBuilder();
        foreach (int n in sizes) {
            bool fanOnly = Array.IndexOf(FanSizes, n) >= 0;
            byte[] rgba = Frame(lum, w, h, n, fanOnly);
            byte[] png = Png(rgba, n);
            pngs.Add(png);
            log.AppendFormat("{0,3} px  {1}  {2,6} bytes\r\n", n, fanOnly ? "fan  " : "whole", png.Length);
            if (!String.IsNullOrEmpty(framesDir)) File.WriteAllBytes(Path.Combine(framesDir, "frame-" + n + ".png"), png);
            if (n == 256) {
                // What the app reads back as the logo's brightness; a test checks these figures.
                long total = 0, soft = 0; int lit = 0;
                for (int i = 0; i < n * n; i++) {
                    int a = rgba[i * 4 + 3], v = (rgba[i * 4] * a + 127) / 255;
                    total += v; if (v > 0) lit++; if (a > 0 && a < 255) soft += v;
                }
                log.AppendFormat("256 px brightness: total {0}, lit pixels {1}, soft-edge total {2}\r\n", total, lit, soft);
            }
        }
        using (var fs = new FileStream(outPath, FileMode.Create, FileAccess.Write))
        using (var bw = new BinaryWriter(fs)) {
            bw.Write((ushort)0); bw.Write((ushort)1); bw.Write((ushort)sizes.Count);
            int offset = 6 + 16 * sizes.Count;
            for (int i = 0; i < sizes.Count; i++) {
                bw.Write((byte)(sizes[i] >= 256 ? 0 : sizes[i])); bw.Write((byte)(sizes[i] >= 256 ? 0 : sizes[i]));
                bw.Write((byte)0); bw.Write((byte)0); bw.Write((ushort)1); bw.Write((ushort)32);
                bw.Write((uint)pngs[i].Length); bw.Write((uint)offset);
                offset += pngs[i].Length;
            }
            foreach (var p in pngs) bw.Write(p);
        }
        log.AppendFormat("{0}: {1} bytes\r\n", outPath, new FileInfo(outPath).Length);
        return log.ToString();
    }
}
'@

$Source = (Resolve-Path $Source).Path
$Out = [IO.Path]::GetFullPath($Out)
if ($FramesDir) { New-Item -ItemType Directory -Force $FramesDir | Out-Null; $FramesDir = (Resolve-Path $FramesDir).Path }
[LogoIcon]::Build($Source, $Out, $FramesDir)
