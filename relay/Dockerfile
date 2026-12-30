FROM python:3.13-slim
WORKDIR /srv
COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt && mkdir /data && chown 65534:65534 /data
COPY app.py .
COPY templates/ templates/
ENV GF_DB=/data/gf-relay.sqlite3 PYTHONDONTWRITEBYTECODE=1
USER 65534:65534
CMD ["waitress-serve","--listen=0.0.0.0:8080","--threads=8","--max-request-body-size=16384","--call","app:create_app"]
