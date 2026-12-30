# SSH server with MariaDB, PostgreSQL and PHP installed as services, for the VYRON test rig.
# Test use only: fixed, public passwords.
FROM debian:13-slim
LABEL vyron-test=1

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      openssh-server sudo procps curl ca-certificates gzip \
      mariadb-server mariadb-client postgresql redis php-cli php-mysql php-pgsql \
 && rm -rf /var/lib/apt/lists/* \
 && mkdir -p /run/sshd

# vyron asks for a password with sudo, deploy does not, as in the other images.
RUN useradd -m -s /bin/bash vyron  && echo 'vyron:vyron-test-pw'   | chpasswd && usermod -aG sudo vyron \
 && useradd -m -s /bin/bash deploy && echo 'deploy:deploy-test-pw' | chpasswd \
 && echo 'deploy ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/deploy && chmod 0440 /etc/sudoers.d/deploy \
 && printf '%s\n' 'PasswordAuthentication yes' 'PermitRootLogin no' 'MaxSessions 128' \
      'MaxStartups 200:30:400' 'PerSourcePenalties no' > /etc/ssh/sshd_config.d/vyron-test.conf

# User vyron with the password vyron-db-pw owns the database vyrondb in both.
RUN service mariadb start \
 && mariadb -e "CREATE DATABASE vyrondb; CREATE USER vyron@'127.0.0.1' IDENTIFIED BY 'vyron-db-pw'; GRANT ALL ON vyrondb.* TO vyron@'127.0.0.1'" \
 && service mariadb stop \
 && service postgresql start \
 && runuser -u postgres -- psql -c "CREATE USER vyron PASSWORD 'vyron-db-pw'" -c 'CREATE DATABASE vyrondb OWNER vyron' \
 && service postgresql stop

COPY entrypoint.sh /usr/local/bin/rig-entrypoint
RUN chmod +x /usr/local/bin/rig-entrypoint

EXPOSE 22
ENTRYPOINT ["/usr/local/bin/rig-entrypoint"]
