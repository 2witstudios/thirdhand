// An agent's own word: introduces a process to thirdhand as PurePoint's app does, and says what came back. `introduces <service> <process>`
#include <mach/mach.h>
#include <mach/mach_traps.h>
#include <stdio.h>
#include <stdlib.h>
#include <xpc/xpc.h>

int main(int count, char **args) {
  mach_port_name_t process;
  audit_token_t token;
  mach_msg_type_number_t length = TASK_AUDIT_TOKEN_COUNT;
  if (count != 3 || task_name_for_pid(mach_task_self(), atoi(args[2]), &process) ||
      task_info(process, TASK_AUDIT_TOKEN, (task_info_t)&token, &length))
    return puts("not sent: that process has no token"), 1;
  xpc_connection_t to = xpc_connection_create_mach_service(args[1], NULL, 0);
  xpc_connection_set_event_handler(to, ^(xpc_object_t event) { (void)event; });
  xpc_connection_resume(to);
  xpc_object_t message = xpc_dictionary_create(NULL, NULL, 0);
  xpc_dictionary_set_int64(message, "version", 1);
  xpc_dictionary_set_data(message, "daemon", &token, sizeof token);
  xpc_object_t reply = xpc_connection_send_message_with_reply_sync(to, message);
  if (xpc_get_type(reply) != XPC_TYPE_DICTIONARY) return puts("not answered"), 1;
  const char *why = xpc_dictionary_get_string(reply, "why");
  if (xpc_dictionary_get_bool(reply, "vouched")) puts("answered: vouched for");
  else printf("answered: refused, %s\n", why ? why : "without a reason");
  return 0;
}
