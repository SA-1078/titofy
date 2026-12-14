// Titofy — Copyright (C) 2026 Titofy
// Licensed under GNU General Public License v3.0 or later.

import 'package:flutter/material.dart';
import '../../../core/services/locale_service.dart';
import '../../../core/theme/colors.dart';
import 'youtube_search_results.dart';

/// Pantalla limpia para una búsqueda sin resultados locales: un mensaje breve y
/// el botón de YouTube; al pulsarlo, los resultados ocupan toda la página.
class YouTubeSearchPanel extends StatefulWidget {
  final String query;
  final LocaleService loc;

  const YouTubeSearchPanel({super.key, required this.query, required this.loc});

  @override
  State<YouTubeSearchPanel> createState() => _YouTubeSearchPanelState();
}

class _YouTubeSearchPanelState extends State<YouTubeSearchPanel> {
  bool _started = false;

  @override
  void didUpdateWidget(covariant YouTubeSearchPanel old) {
    super.didUpdateWidget(old);
    // Otra consulta: volver al estado inicial para no buscar en cada tecla.
    if (old.query.trim() != widget.query.trim()) _started = false;
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final q = widget.query.trim();
    if (_started) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(children: [
            const Icon(Icons.smart_display_rounded, color: Color(0xFFE53935), size: 22),
            const SizedBox(width: 10),
            Expanded(
              child: Text(
                'YouTube · "$q"',
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(fontSize: 20, fontWeight: FontWeight.w800, color: c.textPrimary),
              ),
            ),
          ]),
          const SizedBox(height: 4),
          Text(
            '${widget.loc.t('noResultsFor')} "$q" · ${widget.loc.t('searchOnYouTube')}',
            style: TextStyle(fontSize: 12, color: c.textMuted),
          ),
          const SizedBox(height: 12),
          Expanded(child: YouTubeSearchResults(key: ValueKey(q), query: q)),
        ],
      );
    }
    return Center(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            '${widget.loc.t('noResultsFor')} "$q"',
            textAlign: TextAlign.center,
            style: TextStyle(fontSize: 16, fontWeight: FontWeight.w600, color: c.textSecondary),
          ),
          const SizedBox(height: 20),
          FilledButton.icon(
            style: FilledButton.styleFrom(
              backgroundColor: const Color(0xFFE53935),
              foregroundColor: Colors.white,
              padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 18),
              shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
            ),
            icon: const Icon(Icons.smart_display_rounded, size: 24),
            label: Text(
              widget.loc.t('searchOnYouTube'),
              style: const TextStyle(fontWeight: FontWeight.w800, fontSize: 15),
            ),
            onPressed: () => setState(() => _started = true),
          ),
        ],
      ),
    );
  }
}
