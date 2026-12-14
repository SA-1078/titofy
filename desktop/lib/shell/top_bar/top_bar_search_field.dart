import 'package:flutter/material.dart';
import '../../core/services/library_service.dart';
import '../../core/services/locale_service.dart';
import '../../core/theme/colors.dart';

/// Buscador global de la barra superior (Explorar / Toda la biblioteca).
class TopBarSearchField extends StatelessWidget {
  final LibraryService library;
  final LocaleService loc;

  const TopBarSearchField({super.key, required this.library, required this.loc});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      height: 38,
      constraints: const BoxConstraints(maxWidth: 480),
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: BorderRadius.circular(19),
        border: Border.all(color: c.glassBorder),
      ),
      padding: const EdgeInsets.symmetric(horizontal: 14),
      child: Row(
        children: [
          Icon(Icons.search_rounded, size: 18, color: c.textSecondary),
          const SizedBox(width: 10),
          Expanded(
            child: TextField(
              controller: library.searchController,
              onChanged: (v) => library.setSearchQuery(v),
              style: TextStyle(fontSize: 13, color: c.textPrimary),
              decoration: InputDecoration(
                hintText: loc.t('searchHint'),
                hintStyle: TextStyle(fontSize: 12, color: c.textMuted),
                border: InputBorder.none,
                isDense: true,
                contentPadding: EdgeInsets.zero,
              ),
            ),
          ),
          if (library.searchQuery.isNotEmpty)
            IconButton(
              icon: Icon(Icons.close_rounded, size: 16, color: c.textMuted),
              splashRadius: 14,
              onPressed: () => library.setSearchQuery(''),
            ),
        ],
      ),
    );
  }
}
