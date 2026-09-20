{{/*
Common labels
*/}}
{{- define "gateway.labels" -}}
app.kubernetes.io/name: gateway
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ .Chart.Name }}-{{ .Chart.Version | replace "+" "_" }}
{{- end }}

{{/*
Selector labels
*/}}
{{- define "gateway.selectorLabels" -}}
app.kubernetes.io/name: gateway
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end }}

{{/*
Full name
*/}}
{{- define "gateway.fullname" -}}
{{ .Release.Name }}-gateway
{{- end }}

{{/*
Secret name
*/}}
{{- define "gateway.secretName" -}}
{{- if .Values.gateway.existingSecret }}
{{ .Values.gateway.existingSecret }}
{{- else }}
{{ include "gateway.fullname" . }}-secrets
{{- end }}
{{- end }}
