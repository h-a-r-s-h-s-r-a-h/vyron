# Alpine (BusyBox) SSH server for the VYRON test rig. Test use only.
# Deliberately has no bash: every remote script must work in BusyBox sh.
FROM alpine:3
LABEL vyron-test=1

RUN apk add --no-cache openssh-server openssh-sftp-server openssh-keygen openssh-client git tar sudo ca-certificates openrc

RUN adduser -D -s /bin/ash vyron  && echo 'vyron:vyron-test-pw'   | chpasswd \
 && adduser -D -s /bin/ash deploy && echo 'deploy:deploy-test-pw' | chpasswd \
 && adduser -D -s /bin/ash plain  && echo 'plain:plain-test-pw'   | chpasswd \
 && addgroup vyron wheel \
 && echo '%wheel ALL=(ALL) ALL' > /etc/sudoers.d/wheel \
 && echo 'deploy ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/deploy \
 && chmod 0440 /etc/sudoers.d/wheel /etc/sudoers.d/deploy

RUN printf '%s\n' \
      'PasswordAuthentication yes' \
      'PubkeyAuthentication yes' \
      'PermitRootLogin no' \
      'AllowTcpForwarding yes' \
      'GatewayPorts no' \
      'MaxSessions 128' \
      'MaxStartups 200:30:400' \
      'PerSourcePenalties no' \
      'Subsystem sftp internal-sftp' \
      > /etc/ssh/sshd_config

COPY entrypoint.sh /usr/local/bin/rig-entrypoint
RUN chmod +x /usr/local/bin/rig-entrypoint

EXPOSE 22
ENTRYPOINT ["/usr/local/bin/rig-entrypoint"]
