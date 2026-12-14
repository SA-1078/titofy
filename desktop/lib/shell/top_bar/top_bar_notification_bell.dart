import 'package:flutter/material.dart';
import '../../core/services/notification_service.dart';
import '../../core/theme/colors.dart';
import '../activity_notifications_modal.dart';

/// Campana de actividad y notificaciones con indicador de no leídas.
class TopBarNotificationBell extends StatelessWidget {
  final NotificationService notifs;

  const TopBarNotificationBell({super.key, required this.notifs});

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Stack(
      clipBehavior: Clip.none,
      children: [
        IconButton(
          tooltip: 'Actividad & Notificaciones',
          icon: Icon(Icons.notifications_none_rounded, size: 20, color: c.textSecondary),
          splashRadius: 18,
          onPressed: () => ActivityNotificationsModal.show(context),
        ),
        if (notifs.hasUnread)
          Positioned(
            right: 8,
            top: 8,
            child: Container(
              width: 8,
              height: 8,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: const Color(0xFF00E5FF),
                boxShadow: [
                  BoxShadow(
                    color: const Color(0xFF00E5FF).withOpacity(0.6),
                    blurRadius: 4,
                  ),
                ],
              ),
            ),
          ),
      ],
    );
  }
}
