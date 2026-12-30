# Debian SSH server with systemd as its first program, for services, logs, web servers, cron,
# firewall and packages. Test use only: fixed, public passwords.
FROM debian:13-slim
LABEL vyron-test=1

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      systemd systemd-sysv dbus openssh-server sudo procps iproute2 curl ca-certificates gzip openssl \
      nginx apache2 caddy php-fpm certbot cron ufw firewalld polkitd iptables needrestart fail2ban python3-systemd \
      traceroute bind9-dnsutils netcat-openbsd iputils-ping supervisor nodejs npm \
 && npm install -g pm2 \
 && rm -rf /var/lib/apt/lists/* /root/.npm \
 && systemctl disable apache2 caddy ufw firewalld fail2ban \
 && systemctl mask systemd-udevd.service systemd-modules-load.service systemd-sysctl.service \
      sys-kernel-config.mount sys-kernel-debug.mount sys-kernel-tracing.mount dev-hugepages.mount dev-mqueue.mount

# vyron asks for a password with sudo, deploy does not, as in the other images.
RUN useradd -m -s /bin/bash vyron  && echo 'vyron:vyron-test-pw'   | chpasswd && usermod -aG sudo vyron \
 && useradd -m -s /bin/bash deploy && echo 'deploy:deploy-test-pw' | chpasswd \
 && echo 'deploy ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/deploy && chmod 0440 /etc/sudoers.d/deploy \
 && printf '%s\n' 'PasswordAuthentication yes' 'PermitRootLogin no' 'MaxSessions 128' \
      'MaxStartups 200:30:400' 'PerSourcePenalties no' > /etc/ssh/sshd_config.d/vyron-test.conf

# A service that writes, one that fails, a timer, and a program of Supervisor.
RUN printf '[Unit]\nDescription=Writes a line every second\n[Service]\nExecStart=/bin/sh -c "while :; do echo tick; sleep 1; done"\nExecReload=/bin/true\n[Install]\nWantedBy=multi-user.target\n' > /etc/systemd/system/ticker.service \
 && mkdir /etc/systemd/system/ticker.service.d \
 && printf '[Service]\nLimitNOFILE=4096\n' > /etc/systemd/system/ticker.service.d/limits.conf \
 && printf '[Unit]\nDescription=Always fails\n[Service]\nExecStart=/bin/false\n[Install]\nWantedBy=multi-user.target\n' > /etc/systemd/system/broken.service \
 && printf '[Service]\nType=oneshot\nExecStart=/bin/true\n' > /etc/systemd/system/nightly.service \
 && printf '[Unit]\nDescription=Every night\n[Timer]\nOnCalendar=*-*-* 03:00:00\nOnBootSec=5min\n[Install]\nWantedBy=timers.target\n' > /etc/systemd/system/nightly.timer \
 && printf '[program:queue]\ncommand=/bin/sh -c "while :; do echo working; sleep 1; done"\n' > /etc/supervisor/conf.d/queue.conf \
 && systemctl enable ticker.service broken.service nightly.timer

# firewalld asks polkit, whose own unit needs rights that this container does not have.
RUN printf '[Service]\nType=dbus\nBusName=org.freedesktop.PolicyKit1\nExecStart=/usr/lib/polkit-1/polkitd --no-debug\n' > /etc/systemd/system/polkit.service

COPY entrypoint.sh /usr/local/bin/rig-entrypoint
RUN chmod +x /usr/local/bin/rig-entrypoint

EXPOSE 22
STOPSIGNAL SIGRTMIN+3
ENTRYPOINT ["/usr/local/bin/rig-entrypoint"]
