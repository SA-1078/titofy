import 'package:flutter/material.dart';
import 'package:window_manager/window_manager.dart';
import '../../core/theme/colors.dart';
import '../nav_rail_widgets.dart';

/// Cabecera de la barra lateral: botones de ventana (estilo macOS) y marca Titofy.
class NavRailHeader extends StatelessWidget {
  const NavRailHeader({super.key});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
    // ── Botones de ventana nativa (macOS style) ────────────────────────
    Padding(
      padding: const EdgeInsets.only(left: 18, top: 16, bottom: 16),
      child: Row(
        children: [
          MacDot(
            color: const Color(0xFFFF5F56),
            onTap: () => windowManager.close(),
          ),
          const SizedBox(width: 8),
          MacDot(
            color: const Color(0xFFFFBD2E),
            onTap: () => windowManager.minimize(),
          ),
          const SizedBox(width: 8),
          MacDot(
            color: const Color(0xFF27C93F),
            onTap: () async {
              if (await windowManager.isMaximized()) {
                await windowManager.unmaximize();
              } else {
                await windowManager.maximize();
              }
            },
          ),
        ],
      ),
    ),

    // ── Logo y Marca Titofy ───────────────────────────────────────────
    Padding(
      padding: const EdgeInsets.only(left: 18, right: 18, bottom: 16),
      child: Row(
        children: [
          Container(
            width: 32,
            height: 32,
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(9),
              boxShadow: [
                BoxShadow(
                  color: c.primary.withValues(alpha: 0.35),
                  blurRadius: 8,
                  offset: const Offset(0, 2),
                ),
              ],
            ),
            clipBehavior: Clip.antiAlias,
            child: Image.asset(
              'assets/images/logo.png',
              fit: BoxFit.cover,
            ),
          ),
          const SizedBox(width: 10),
          Text(
            'Titofy',
            style: TextStyle(
              color: c.textPrimary,
              fontSize: 18,
              fontWeight: FontWeight.w900,
              letterSpacing: -0.5,
            ),
          ),
        ],
      ),
    ),
      ],
    );
  }
}
