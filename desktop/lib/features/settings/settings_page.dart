import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../core/theme/colors.dart';
import '../../core/services/api_service.dart';
import '../../core/services/locale_service.dart';
import 'sections/about_section.dart';
import 'sections/appearance_section.dart';
import 'sections/engine_section.dart';
import 'sections/library_section.dart';
import 'sections/visualizer_section.dart';

/// Pantalla de Configuración, Tema, Idioma, Biblioteca y Diagnóstico del Sistema
class SettingsPage extends StatefulWidget {
  const SettingsPage({super.key});

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  late final TextEditingController _urlCtrl;

  @override
  void initState() {
    super.initState();
    final api = context.read<ApiService>();
    _urlCtrl = TextEditingController(text: api.baseUrl);
  }

  @override
  void dispose() {
    _urlCtrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final loc = context.watch<LocaleService>();
    final c = context.colors;

    return Scaffold(
      backgroundColor: Colors.transparent,
      body: SingleChildScrollView(
        padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 20),
        physics: const BouncingScrollPhysics(),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // ── Cabecera Principal ──────────────────────────────────────────
            Row(
              children: [
                Container(
                  width: 46,
                  height: 46,
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(14),
                    gradient: c.primaryGradient,
                    boxShadow: [
                      BoxShadow(
                        color: c.primary.withOpacity(0.35),
                        blurRadius: 16,
                      ),
                    ],
                  ),
                  child: const Center(
                    child: Icon(Icons.settings_rounded, color: Colors.white, size: 24),
                  ),
                ),
                const SizedBox(width: 16),
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      loc.t('settings'),
                      style: TextStyle(
                        fontSize: 22,
                        fontWeight: FontWeight.w800,
                        color: c.textPrimary,
                        letterSpacing: -0.4,
                      ),
                    ),
                    const SizedBox(height: 2),
                    Text(
                      'Personaliza el tema, idioma, biblioteca local y conexión con el motor de IA',
                        style: TextStyle(fontSize: 12, color: c.textSecondary),
                      ),
                    ],
                  ),
                ],
              ),

            const SizedBox(height: 24),
            const ThemeSection(),
            const SizedBox(height: 20),
            const LanguageSection(),
            const SizedBox(height: 20),
            const VisualizerSection(),
            const SizedBox(height: 20),
            const LibrarySection(),
            const SizedBox(height: 20),
            EngineSection(urlController: _urlCtrl),
            const SizedBox(height: 20),
            const AboutSection(),
          ],
        ),
      ),
    );
  }
}
