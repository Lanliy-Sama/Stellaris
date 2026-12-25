import 'dart:io';

import 'package:stellaris_game/utils/hidden_process.dart';
import 'package:stellaris_game/utils/logger.dart';
import 'package:stellaris_game/utils/room_share.dart';
import 'package:stellaris_game/utils/runtime_platform.dart';

/// 运行时注册 `stellarisgame://`（Windows HKCU）。
/// Android / iOS / macOS 已在系统清单声明；安装包另写 HKLM。
Future<void> registerJoinProtocol() async {
  if (!RuntimePlatform.isWindows) return;
  try {
    final exe = Platform.resolvedExecutable;
    final command = '"$exe" "%1"';
    const root = 'HKCU\\Software\\Classes\\$kJoinAppScheme';
    await runHidden('reg', ['add', root, '/ve', '/d', 'URL:Stellaris Game', '/f']);
    await runHidden('reg', ['add', root, '/v', 'URL Protocol', '/d', '', '/f']);
    await runHidden('reg', [
      'add',
      '$root\\shell\\open\\command',
      '/ve',
      '/d',
      command,
      '/f',
    ]);
    appLogger.d('[JoinLink] 已注册 $kJoinAppScheme:// → $exe');
  } catch (e) {
    appLogger.d('[JoinLink] 注册 $kJoinAppScheme 失败: $e');
  }
}
