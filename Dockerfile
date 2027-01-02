# Serves the prebuilt files in site/ on port 3000 (platform convention). Nothing is compiled here.
FROM nginx:alpine
COPY nginx.conf /etc/nginx/conf.d/default.conf
COPY site/ /usr/share/nginx/html/
EXPOSE 3000
