# Throwaway benchmark database. Reachable only on the private "bench" Docker network,
# no published port, so trust auth is used instead of storing a password.
FROM postgres:18
ENV POSTGRES_USER=bench POSTGRES_DB=claims POSTGRES_HOST_AUTH_METHOD=trust
COPY init.sql /docker-entrypoint-initdb.d/
