FROM nginx:alpine

COPY index.html login.html admins.html recovery.html fuckit.html header.html /usr/share/nginx/html/
COPY css /usr/share/nginx/html/css
COPY js /usr/share/nginx/html/js
COPY nginx/default.conf.template /etc/nginx/templates/default.conf.template

EXPOSE 80

