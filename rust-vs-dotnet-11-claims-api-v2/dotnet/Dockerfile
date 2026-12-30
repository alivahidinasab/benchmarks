# .NET 11 with the JIT, a plain `dotnet publish`. "default" and "tuned" are the same program with other settings:
#   DB_OPTIONS="No Reset On Close=true"  don't reset the session when a connection goes back to the pool (deadpool's fast mode doesn't, either)
#   GC_SERVER=0                          workstation instead of server garbage collector: faster here, with 2 CPUs and 512 MB
FROM mcr.microsoft.com/dotnet/sdk:11.0 AS build
WORKDIR /src
COPY Claims.csproj Program.cs ./
RUN dotnet publish -c Release -o /app

FROM mcr.microsoft.com/dotnet/aspnet:11.0
WORKDIR /app
COPY --from=build /app .
ARG DB_OPTIONS=""
ARG GC_SERVER=1
ENV ASPNETCORE_HTTP_PORTS=8080 DB_OPTIONS="$DB_OPTIONS" DOTNET_gcServer="$GC_SERVER"
ENTRYPOINT ["dotnet", "Claims.dll"]
