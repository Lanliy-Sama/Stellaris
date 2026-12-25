import 'package:stellaris_game/ui/widgets/stellaris_card.dart';
import 'package:stellaris_game/ui/widgets/stellaris_grouped_tile.dart';
import 'package:stellaris_game/ui/widgets/section_header.dart';
import 'package:flutter/material.dart';

class StellarisSettingItem {
  const StellarisSettingItem({
    required this.icon,
    required this.label,
    required this.onTap,
    this.subtitle,
    this.subtitleMuted = false,
  });

  final IconData icon;
  final String label;
  final String? subtitle;
  final bool subtitleMuted;
  final VoidCallback onTap;
}

/// 延迟构建行：FormCard 构建时注入 index/count，自动处理分隔线与首尾圆角。
/// 通常返回 [StellarisGroupedTile]（需要响应 signal 时可包一层 `Watch`）。
typedef StellarisSettingRow = Widget Function(int index, int count);

/// 设置页分区：小标题与分组卡片。
class StellarisSettingsSection extends StatelessWidget {
  const StellarisSettingsSection({
    super.key,
    required this.title,
    required this.items,
  });

  final String title;
  final List<StellarisSettingItem> items;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SectionHeader(title: title, tone: SectionHeaderTone.muted),
        StellarisCard(
          padding: EdgeInsets.zero,
          child: Column(
            children: [
              for (var i = 0; i < items.length; i++)
                StellarisGroupedTile(
                  icon: items[i].icon,
                  label: items[i].label,
                  subtitle: items[i].subtitle,
                  subtitleMuted: items[i].subtitleMuted,
                  onTap: items[i].onTap,
                  index: i,
                  count: items.length,
                ),
            ],
          ),
        ),
      ],
    );
  }
}

/// 设置子页内多行开关/表单的卡片容器。
///
/// [rows] 用 builder 延迟构建，[StellarisGroupedTile] 自动获得 index/count，
/// 条件增减行时无需手写下标。
class StellarisSettingsFormCard extends StatelessWidget {
  const StellarisSettingsFormCard({
    super.key,
    required this.rows,
    this.title,
    this.subtitle,
  });

  final List<StellarisSettingRow> rows;
  final String? title;
  final String? subtitle;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (title != null)
          SectionHeader(
            title: title!,
            subtitle: subtitle,
            tone: SectionHeaderTone.muted,
          ),
        StellarisCard(
          padding: EdgeInsets.zero,
          child: Column(
            children: [
              for (var i = 0; i < rows.length; i++) rows[i](i, rows.length),
            ],
          ),
        ),
      ],
    );
  }
}
