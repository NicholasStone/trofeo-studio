"""Reproduce the curated builtin from the already available local upstream WebM.

Offline only; never downloads or touches a running Studio. Runtime needs no ffmpeg.
"""
from pathlib import Path
import hashlib
import json
import subprocess
import shutil
from pet_subject_metrics import VIEWPORT
from PIL import Image
import numpy as np

root = Path(__file__).resolve().parents[1]
source = root / 'artifacts/dsh-pet-source/dsh-pet/assets/webm'
target = root / 'studio-assets/pets/dsh'
receipt = root / 'artifacts/pet-12fps'
music_envelopes = {'idle_flute': (36, 11, 273, 169), 'idle_violin': (68, 29, 235, 173)}
# The original seven remain first in each group for v1 and state-entry compatibility.
groups = {
    'idle': [('idle', '待机呼吸休闲'), ('idle_hum', '悠闲哼歌'),
             ('idle_stretch', '超大伸懒腰'), ('idle_fan', '摇扇纳凉'), ('idle_cat', '撸猫')],
    'thinking': [('thinking', '工作状态-思考冒泡'),
                 ('thinking_cube', '原地专心玩魔方')],
    'working': [('working', '工作状态-忙碌点按'), ('working_code', '写代码'), ('working_notes', '轻快记录')],
    'result': [('result', '工作状态-清点归档'), ('result_gift', '拆礼物'), ('result_bow', '女仆屈膝礼仪')],
    'waiting': [('waiting', '工作状态-原地踱步张望'), ('waiting_look', '东张西望'), ('waiting_meal', '期待开饭')],
    'success': [('success', '工作状态-雀跃庆祝'), ('success_happy', '点击回应-开心跃动'), ('success_wave', '点击回应-元气挥手')],
    'error': [('error', '工作状态-垂头叹气冒汗'), ('error_dizzy', '碰撞回应-眩晕扶额'), ('error_game', '玩游戏气急败坏')],
    'music': [('idle_sway', '轻快摇摆舞'), ('idle_flute', '吹笛子'), ('idle_violin', '小提琴演奏')],
}
# Delete only this repository's generated action directories, including retired
# clips and stale numbered frames. Never follow a substituted output directory.
def reset_generated_actions(repo: Path):
    output = repo / 'studio-assets/pets/dsh'
    assert output.resolve() == repo.resolve() / 'studio-assets/pets/dsh'
    for directory in output.iterdir():
        if directory.is_dir():
            assert not directory.is_symlink()
            shutil.rmtree(directory)


def main():
    assert len(list(source.glob('*.webm'))) == 115
    manifest = json.loads((target / 'manifest.json').read_text())
    # Immutable pre-0.18 counts preserve exact clip durations across rebuilds.
    previous = json.loads((root / 'studio-assets/pets/dsh-v0171/manifest.json').read_text())
    manifest['groups'] = {state: [key for key, _ in clips] for state, clips in groups.items()}
    manifest['source_commit'] = 'bea9f734ae540a5815db0dacee38093fd79c9a02'
    manifest['changes'] = ('Offline libvpx-vp9 alpha decoding; Lanczos 640x360 to 320x180 RGBA PNG; '
                           'all clips 12fps, original playback durations retained. Shared source-space '
                           'viewport [71,0,178,175], spine x=160 and ground y=174; characters already '
                           'share source scale. Reserve identical overhead FX space in every action; '
                           'no per-action alpha union controls scale. All RGBA frames and decorations '
                           'remain intact. Added music-only idle_sway, idle_flute and idle_violin. '
                           'Original WebM excluded.')
    manifest['clips'] = {}
    receipt.mkdir(parents=True, exist_ok=True)
    reset_generated_actions(root)
    records = []
    for state, clips in groups.items():
        for key, name in clips:
            webm = source / (name + '.webm')
            probe = json.loads(subprocess.check_output([
                '/opt/homebrew/bin/ffprobe', '-v', 'error', '-show_streams', '-show_format', '-of', 'json', str(webm)]))
            stream, = probe['streams']
            assert stream['codec_name'] == 'vp9' and (stream['width'], stream['height']) == (640, 360)
            assert any(k.lower() == 'alpha_mode' and v == '1' for k, v in stream['tags'].items())
            duration = float(probe['format']['duration'])
            assert 0 < duration <= 12 and webm.stat().st_size <= 16 * 1024**2
            rate = 12
            # 老 22 段沿用冻结帧数；新音乐段取完整采样帧，尾差不足一帧。
            frames = (previous['clips'][key]['frames'] * rate // previous['clips'][key]['fps']
                      if key in previous['clips'] else int(duration * rate))
            directory = target / key
            directory.mkdir(exist_ok=True)
            subprocess.run(['/opt/homebrew/bin/ffmpeg', '-nostdin', '-v', 'error', '-y',
                            '-threads', '1', '-c:v', 'libvpx-vp9', '-i', str(webm), '-map', '0:v:0', '-an', '-sn',
                            '-filter_threads', '1', '-vf', f'fps={rate},scale=320:180:flags=lanczos,format=rgba',
                            '-frames:v', str(frames), '-start_number', '0', '-threads', '1', str(directory / '%03d.png')], check=True)
            files = sorted(directory.glob('*.png'))
            assert len(files) == frames and frames <= 144
            left, top, right, bottom = 320, 180, 0, 0
            for file in files:
                image = Image.open(file)
                assert image.mode == 'RGBA' and image.size == (320, 180)
                alpha = np.asarray(image)[:, :, 3]
                assert (alpha == 0).any() and ((alpha > 0) & (alpha < 255)).any()
                y, x = np.where(alpha > 4)
                # 音乐段画面允许在共享视口边缘截断（装饰音符/光点，以及吹笛子
                # 乐句的短暂侧身越界）；冻结包络防止进一步越界，不按动作并集
                # 裁剪或缩放，以保留所有动作相同的人物尺度和锚点。
                if key in music_envelopes:
                    l, t, r, b = music_envelopes[key]
                    assert l <= x.min() and t <= y.min() and x.max() < r and y.max() < b, (
                        '音乐段越界包络', key, file.name, int(x.min()), int(y.min()), int(x.max())+1, int(y.max())+1)
                left, top = min(left, int(x.min())), min(top, int(y.min()))
                right, bottom = max(right, int(x.max()) + 1), max(bottom, int(y.max()) + 1)
            # 老 22 段及摇摆舞仍要求全部可见像素包含于原共享视口。
            crop = VIEWPORT.copy()
            x, y, w, h = crop
            if key not in music_envelopes:
                assert x <= left and y <= top and right <= x+w and bottom <= y+h, (key, left, top, right, bottom)
            manifest['clips'][key] = {
                'name': name, 'frames': len(files), 'fps': rate, 'source_duration_ms': round(duration * 1000),
                'source_sha256': hashlib.sha256(webm.read_bytes()).hexdigest(), 'crop': crop,
            }
            record = {'action': key, 'state': state, **manifest['clips'][key], 'bytes': sum(f.stat().st_size for f in files),
                      'alpha_bounds': [left, top, right, bottom]}
            records.append(record)
            print(json.dumps(record, ensure_ascii=False), flush=True)
    (target / 'manifest.json').write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + '\n')
    total = sum(p.stat().st_size for p in target.rglob('*') if p.is_file())
    assert total <= 96 * 1024**2, total
    (receipt / 'conversion.json').write_text(json.dumps({
        'input_webm_count': 115, 'source_commit': manifest['source_commit'], 'clips': records,
        'actions': len(records), 'frames': sum(r['frames'] for r in records), 'asset_bytes': total,
        'legacy_frames': sum(c['frames'] for c in previous['clips'].values()), 'builtin_budget_bytes': 96 * 1024**2,
        'groups': manifest['groups'], 'viewport': VIEWPORT, 'source_spine_x': 160, 'source_ground_y': 174, 'rgba_pixels_unchanged': True, 'offline': True, 'webm_bundled': False,
    }, ensure_ascii=False, indent=2) + '\n')
    print(f'Converted {len(records)} actions / {sum(r["frames"] for r in records)} frames / {total} bytes')


if __name__ == "__main__":
    main()
