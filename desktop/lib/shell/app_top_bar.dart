import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import 'package:window_manager/window_manager.dart';
import '../core/theme/colors.dart';
import '../core/services/api_service.dart';
import '../core/services/library_service.dart';
import '../core/services/locale_service.dart';
import '../core/services/notification_service.dart';
import 'window_controls.dart';
import 'top_bar/top_bar_ai_status_chip.dart';
import 'top_bar/top_bar_notification_bell.dart';
import 'top_bar/top_bar_profile_pill.dart';
import 'top_bar/top_bar_search_field.dart';

/// Barra Superior Persistente de la Aplicación para todas las pantallas
class AppTopBar extends StatelessWidget {
  final int selectedIndex;
  final int? selectedPlaylistId;
  final VoidCallback onBack;
  final VoidCallback? onForward;

  const AppTopBar({
    super.key,
    required this.selectedIndex,
    this.selectedPlaylistId,
    required this.onBack,
    this.onForward,
  });

  String _getPageTitle(LocaleService loc) {
    if (selectedPlaylistId != null) return 'Lista de reproducción';
    switch (selectedIndex) {
      case 0:
        return loc.t('music');
      case 1:
        return 'Estudio IA & Sincronización';
      case 2:
        return 'Visualizador de Espectro';
      case 3:
        return loc.t('albums');
      case 4:
        return loc.t('settings');
      case 5:
        return loc.t('favorites');
      case 6:
        return 'Historial de Reproducción';
      case 7:
        return 'Toda la biblioteca';
      default:
        return 'Titofy';
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final api = context.watch<ApiService>();
    final loc = context.watch<LocaleService>();
    final notifs = context.watch<NotificationService>();
    final library = context.watch<LibraryService>();

    final isSearchingScreen = (selectedPlaylistId == null && (selectedIndex == 0 || selectedIndex == 7));

    return GestureDetector(
      onPanStart: (_) => windowManager.startDragging(),
      child: Container(
        height: 58,
        padding: const EdgeInsets.symmetric(horizontal: 20),
        decoration: BoxDecoration(
          color: c.background,
          border: Border(bottom: BorderSide(color: c.glassBorder.withOpacity(0.3))),
        ),
        child: Row(
          children: [
            // ── Flechas de Navegación ──────────────────────────────────────
            Row(
              children: [
                IconButton(
                  tooltip: 'Atrás',
                  icon: Icon(
                    Icons.arrow_back_ios_rounded,
                    size: 15,
                    color: (selectedPlaylistId != null || selectedIndex != 0) ? c.textPrimary : c.textMuted.withOpacity(0.5),
                  ),
                  constraints: const BoxConstraints(),
                  padding: const EdgeInsets.all(8),
                  splashRadius: 18,
                  onPressed: (selectedPlaylistId != null || selectedIndex != 0) ? onBack : null,
                ),
                const SizedBox(width: 4),
                IconButton(
                  tooltip: 'Adelante',
                  icon: Icon(Icons.arrow_forward_ios_rounded, size: 15, color: c.textMuted.withOpacity(0.5)),
                  constraints: const BoxConstraints(),
                  padding: const EdgeInsets.all(8),
                  splashRadius: 18,
                  onPressed: onForward,
                ),
              ],
            ),

            const SizedBox(width: 18),

            // ── Título o Buscador según la Pantalla Activa ────────────────
            if (isSearchingScreen)
              Expanded(
                child: TopBarSearchField(library: library, loc: loc),
              )
            else
              Expanded(
                child: Text(
                  _getPageTitle(loc),
                  style: TextStyle(
                    fontSize: 15,
                    fontWeight: FontWeight.w700,
                    color: c.textPrimary,
                    letterSpacing: -0.3,
                  ),
                ),
              ),

            const SizedBox(width: 16),

            // ── Indicador del motor de IA (nativo o servidor) ─────────────
            TopBarAiStatusChip(api: api, loc: loc),

            const SizedBox(width: 12),

            // ── Campana Interactiva de Notificaciones & Actividad ────────
            TopBarNotificationBell(notifs: notifs),

            const SizedBox(width: 8),

            // ── Perfil de Usuario y Acceso Rápido a Tema (Estilo UI_titofy_3) ───
            const TopBarProfilePill(),

            const SizedBox(width: 14),

            // ── Controles de Ventana Nativa (Minimizar, Maximizar, Cerrar) ──
            WindowControls(isDark: c.isDark),
          ],
        ),
      ),
    );
  }
}
